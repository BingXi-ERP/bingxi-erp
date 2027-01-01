/**
 * usePcProc.ts - 采购合同流程操作 composable
 * 封装采购合同提交审批/审批（通过/拒绝）/执行/删除/导出等流程性方法
 */
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { ElMessageBox } from 'element-plus';
import { msg } from '@/utils/message';
import { triggerBlobDownload } from '@/utils/export';
import { i18n } from '@/i18n';
import {
  promptApprovalReason,
  promptCancelReason,
  promptRejectReason,
  promptContractExecute,
} from '@/composables/useActionPrompts';
import {
  deletePurchaseContract,
  approvePurchaseContract,
  rejectPurchaseContract,
  executePurchaseContract,
  cancelPurchaseContract,
  getPurchaseContract,
  getPurchaseContractItems,
  exportPurchaseContracts,
  type PurchaseContract,
} from '@/api/purchase-contract';
import { printSingleDocument, type PrintColumn } from '@/utils/print';
import { getProductById, type Product } from '@/api/product';
import { logAuxLoadFailure } from '@/utils/logger';
import { logger } from '@/utils/logger';

/** 刷新回调 */
interface RefreshCallbacks {
  getList: () => Promise<void>;
}

/**
 * 采购合同流程操作方法集合
 */
export function usePcProc(refresh: RefreshCallbacks) {
  /**
   * 审批通过（draft → active，仅 draft 可审）：理由必填，先经 promptApprovalReason(true) 采集再提交，
   * 取消采集框即中止整条链（不是失败，不弹错误）。
   * 端点 POST /purchase/purchase-contracts/{id}/approve，理由落 purchase_contracts.approval_reason 列；
   * 拒绝走独立端点（见 handleReject），禁止用本端点兼职放行拒绝。
   * 端点成功出参是含记录 ID 的后端拼接文案 ⇒ 不外显，提示一律走 i18n。
   */
  const handleApprove = async (row: PurchaseContract) => {
    const approvalReason = await promptApprovalReason(true);
    if (approvalReason === null) return;
    try {
      await approvePurchaseContract(row.id, { approval_reason: approvalReason });
      msg.success('approveSuccess');
      await refresh.getList();
    } catch (error: unknown) {
      logger.error(i18n.global.t('purchaseContract.message.approveFailed'), error);
      if (!isGlobalErrorShown(error)) {
        msg.error('approveFailed');
      }
    }
  };

  /**
   * 提交审批入口。后端合同状态机只有 draft→active（approve）与 draft→rejected（reject），
   * 无「待审批」中间态、也没有独立提交端点 ⇒ 本入口与「审批通过」是同一端点同一动作，
   * 直接复用 handleApprove 的理由采集与提交，不发空体（通过理由必填，缺体/空白一律 400）。
   */
  const handleSubmit = (row: PurchaseContract) => handleApprove(row);

  /**
   * 审批拒绝（draft → rejected 终态，与作废 cancelled 语义不可互替，仅 draft 可拒）：
   * 理由必填，先经 promptRejectReason() 采集再提交，取消采集框即中止整条链。
   * 端点 POST /purchase/purchase-contracts/{id}/reject（与 approve 各自独立），
   * 理由落 purchase_contracts.rejected_reason 列。
   * 端点成功出参是含记录 ID 的后端拼接文案 ⇒ 不外显，提示一律走 i18n。
   */
  const handleReject = async (row: PurchaseContract) => {
    const reason = await promptRejectReason();
    if (reason === null) return;
    try {
      await rejectPurchaseContract(row.id, { reason });
      msg.success('rejectSuccess');
      await refresh.getList();
    } catch (error: unknown) {
      logger.error(i18n.global.t('purchaseContract.message.rejectFailed'), error);
      if (!isGlobalErrorShown(error)) {
        msg.error('rejectFailed');
      }
    }
  };

  /** 执行 */
  const handleExecute = async (row: PurchaseContract) => {
    // 后端执行请求必填 execution_type/execution_amount/execution_date：
    // 逐项弹框真实采集，取消即中断，绝不塞默认值；execution_type 取值 = purchase_contract_execution 词表（PARTIAL/COMPLETE）。
    const form = await promptContractExecute(
      [
        { value: 'PARTIAL', label: i18n.global.t('actionForm.executeTypePartial') },
        { value: 'COMPLETE', label: i18n.global.t('actionForm.executeTypeComplete') },
      ],
      true
    );
    if (!form || !form.execution_date) return;
    try {
      await executePurchaseContract(row.id, {
        execution_type: form.execution_type,
        execution_amount: form.execution_amount,
        execution_date: form.execution_date,
        remark: form.remark,
      });
      msg.success('executeSuccess');
      await refresh.getList();
    } catch (error) {
      logger.error(i18n.global.t('purchaseContract.message.executeFailed'), error);
    }
  };

  /**
   * 取消 / 作废（draft | active → cancelled 终态，仅草稿或活跃可取消，与拒绝 rejected 语义不可互替）：
   * 先二次确认再经 promptCancelReason() 采集原因，取消确认框或原因框即中止整条链（不是失败，不弹错误）。
   * 端点 PUT /purchase/purchase-contracts/{id}/cancel，原因仅进操作日志/审计（本表无 cancel_reason 列）；
   * 端点成功出参是含记录 ID 的后端拼接文案 ⇒ 不外显，提示一律走 i18n。
   */
  const handleCancel = async (row: PurchaseContract) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('purchaseContract.proc.cancelConfirm'),
        i18n.global.t('purchaseContract.proc.cancelTitle'),
        { type: 'warning' }
      );
      const reason = await promptCancelReason();
      if (reason === null) return;
      await cancelPurchaseContract(row.id, reason);
      logger.info(i18n.global.t('purchaseContract.proc.cancelSuccess'), { contractId: row.id });
      msg.success('cancelSuccess');
      await refresh.getList();
    } catch (error: unknown) {
      if (isGlobalErrorShown(error)) return;
      logger.error(i18n.global.t('purchaseContract.proc.cancelFailed'), error);
      msg.error('cancelFailed');
    }
  };

  /**
   * 盖章打印（浏览器本地打印，不落后端端点）：拉取合同正文与明细后走通用 printSingleDocument，
   * 明细行产品名优先取明细自带快照、缺失再回源产品主档；产品主档拉取失败仅记日志不阻断打印。
   */
  const handlePrintStamped = async (row: PurchaseContract) => {
    try {
      const [contract, items] = await Promise.all([
        getPurchaseContract(row.id),
        getPurchaseContractItems(row.id),
      ]);

      const products = new Map<number, Product>();
      const productIds = [
        ...new Set(
          items.data.map(item => item.product_id).filter((id): id is number => id != null)
        ),
      ];
      await Promise.all(
        productIds.map(async id => {
          try {
            const res = await getProductById(id);
            if (res.data) products.set(id, res.data);
          } catch (e: unknown) {
            logAuxLoadFailure(i18n.global.t('purchaseContract.proc.printProductFailed'), e);
          }
        })
      );

      const itemColumns: PrintColumn<Record<string, unknown>>[] = [
        { key: 'line_no', title: i18n.global.t('purchaseContract.table.colIndex') },
        {
          key: 'product_id',
          title: i18n.global.t('purchaseContract.form.colProductName'),
          formatter: (_v, item) => {
            const product =
              item.product_id != null ? products.get(item.product_id as number) : undefined;
            return (
              [product?.product_name, product?.product_code].filter(Boolean).join(' ') ||
              i18n.global.t('purchaseContract.proc.noItems')
            );
          },
        },
        { key: 'quantity', title: i18n.global.t('purchaseContract.form.colQuantity') },
        { key: 'unit', title: i18n.global.t('purchaseContract.form.colUnit') },
        { key: 'unit_price', title: i18n.global.t('purchaseContract.form.colUnitPrice') },
        { key: 'amount', title: i18n.global.t('purchaseContract.form.colAmount') },
      ];

      printSingleDocument<Record<string, unknown>>({
        title: i18n.global.t('purchaseContract.index.title'),
        info: {
          contractNo: contract.data.contract_no,
          contractName: contract.data.contract_name,
          supplier: contract.data.supplier_name ?? '-',
          totalAmount:
            contract.data.total_amount == null ? '-' : String(contract.data.total_amount),
          signedDate: contract.data.signed_date ?? '-',
          effectiveDate: contract.data.effective_date ?? '-',
          expiryDate: contract.data.expiry_date ?? '-',
          status: contract.data.status ?? '-',
          remarks: contract.data.remark ?? '-',
        },
        items: items.data as unknown as Record<string, unknown>[],
        itemColumns,
        footer: { signature: i18n.global.t('purchaseContract.proc.printSignature') },
        resourceType: 'purchase_contracts',
        resourceId: String(row.id),
      });
      logger.info(i18n.global.t('purchaseContract.proc.printSuccess'), { id: row.id });
      msg.printOpened();
    } catch (error: unknown) {
      if (isGlobalErrorShown(error)) return;
      logger.error(i18n.global.t('purchaseContract.message.printFailed'), error);
      msg.error('printFailed');
    }
  };

  /** 删除 */
  const handleDelete = async (row: PurchaseContract) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('purchaseContract.table.deleteConfirm'),
        i18n.global.t('common.message.confirmTitle'),
        { type: 'warning' }
      );
      await deletePurchaseContract(row.id);
      msg.success('deleteSuccess');
      await refresh.getList();
    } catch (error) {
      logger.error(i18n.global.t('purchaseContract.message.deleteFailed'), error);
    }
  };

  /** 导出采购合同 xlsx（GET /purchase/purchase-contracts/export 返回 blob，触发浏览器下载） */
  const handleExport = async () => {
    try {
      const blob = await exportPurchaseContracts();
      triggerBlobDownload(
        blob as Blob,
        `${i18n.global.t('purchaseContract.message.exportFilename')}_${new Date().toISOString().split('T')[0]}.xlsx`
      );
      msg.success('exportSuccess');
    } catch (error) {
      logger.error(i18n.global.t('purchaseContract.message.exportFailed'), error);
      if (!isGlobalErrorShown(error)) {
        msg.error('exportFailed');
      }
    }
  };

  return {
    handleSubmit,
    handleApprove,
    handleReject,
    handleExecute,
    handleCancel,
    handlePrintStamped,
    handleDelete,
    handleExport,
  };
}
