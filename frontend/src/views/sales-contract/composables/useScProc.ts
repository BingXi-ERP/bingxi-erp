/**
 * useScProc.ts - 销售合同流程操作 composable
 * 封装销售合同提交审批/审批（通过/拒绝）/执行/删除/打印/导出/查看等流程性方法
 */
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { isDialogDismissal } from '@/utils/monitor';
import { ElMessage, ElMessageBox } from 'element-plus';
import { msg } from '@/utils/message';
import { i18n } from '@/i18n';
import { logger } from '@/utils/logger';
import {
  promptCancelReason,
  promptApprovalReason,
  promptRejectReason,
  promptContractExecute,
} from '@/composables/useActionPrompts';
import {
  getSalesContract,
  getSalesContractItems,
  deleteSalesContract,
  approveSalesContract,
  rejectSalesContract,
  executeSalesContract,
  cancelSalesContract,
  type SalesContract,
  type SalesContractItem,
} from '@/api/sales-contract';
import { formatCurrency, getStatusLabel } from './scFmts';
import { escapeHtml } from '@/utils/print';
import { getProductById, type Product } from '@/api/product';
import { logAuxLoadFailure } from '@/utils/logger';
// 导出走后端带水印 xlsx 接口
import { exportFromBackend } from '@/utils/export';
import { h, type VNode } from 'vue';

/**
 * 合同金额归一：后端 total_amount 为 Decimal ⇒ 出参 JSON 字符串（或 null），
 * formatCurrency 只接受 number，故消费处 Number() 归一、null 透传，禁止对字符串直接 .toFixed。
 */
const fmtContractAmount = (amount: string | null) =>
  formatCurrency(amount == null ? null : Number(amount));

/**
/**
 * composable 内取 i18n 文案（非组件环境无 setup 作用域，走 i18n.global，
 * 与本文件执行类型选项 actionForm.executeType* 的取法同源）。
 * @param key 文案键；named 可选具名插值参数
 * @returns 当前语言下的文案
 */
const tr = (key: string, named?: Record<string, string | number>): string =>
  named === undefined ? i18n.global.t(key) : i18n.global.t(key, named);

/**
 * 构造销售合同详情弹层的消息 VNode。
 * 功能：把标签与值逐字段渲染成行，标签取 salesContract.proc.label* 文案键，值一律走 Vue
 * 文本节点进 DOM、绝不拼 HTML 字符串，使人工程录入字段（编号/名称/客户/付款条件/付款方式/
 * 交货地点等）携带标签片段时只按字面显示，杜绝弹层被当 HTML 解析执行的结构型注入面。
 * 调用方：handleView（经 ElMessageBox.alert 的 VNode 消息通道渲染）。
 * 入参：row 销售合同行对象；文本字段可空（空值显示 '-'），total_amount 为 Decimal 字符串，
 * 经 fmtContractAmount 归一后作文本值渲染；状态取 utils/sales-contract-status 权威词表
 * （经 scFmts::getStatusLabel），不外显裸枚举。
 * 传给谁：ElMessageBox.alert 的 message 形参。
 * 存什么：不保存状态；同入参必同出参。
 * 存哪里：本文件导出；后续结构化弹层复用本入口，禁止在调用点另写私有拼装副本。
 */
export const buildScContractDetailMessage = (row: SalesContract): VNode => {
  /** 单字段行：strong 标签 + 文本节点值（空值占位 '-'） */
  const fieldRow = (labelKey: string, value: string | null | undefined) =>
    h('p', { style: { whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' } }, [
      h('strong', `${tr(labelKey)}: `),
      value == null || value === '' ? '-' : value,
    ]);
  return h('div', [
    fieldRow('salesContract.proc.labelContractNo', row.contract_no),
    fieldRow('salesContract.proc.labelContractName', row.contract_name),
    fieldRow('salesContract.proc.labelCustomer', row.customer_name),
    fieldRow('salesContract.proc.labelTotalAmount', fmtContractAmount(row.total_amount)),
    fieldRow('salesContract.proc.labelSignedDate', row.signed_date),
    fieldRow('salesContract.proc.labelEffectiveDate', row.effective_date),
    fieldRow('salesContract.proc.labelExpiryDate', row.expiry_date),
    fieldRow('salesContract.proc.labelStatus', getStatusLabel(row.status)),
    fieldRow('salesContract.proc.labelPaymentTerms', row.payment_terms),
    fieldRow('salesContract.proc.labelPaymentMethod', row.payment_method),
    fieldRow('salesContract.proc.labelDeliveryDate', row.delivery_date),
    fieldRow('salesContract.proc.labelDeliveryLocation', row.delivery_location),
    fieldRow('salesContract.proc.labelQualityTerms', row.quality_terms),
    fieldRow('salesContract.proc.labelBreachLiability', row.breach_liability),
    fieldRow('salesContract.proc.labelDisputeResolution', row.dispute_resolution),
    fieldRow('salesContract.proc.labelPerformancePeriod', row.performance_period),
    fieldRow('salesContract.form.labelRemarks', row.remark),
  ]);
};

/**
 * 刷新回调
 * getQueryParams：导出时透传列表筛选条件（keyword/status/customer_id），保证导出与列表同口径
 */
interface RefreshCallbacks {
  getList: () => Promise<void>;
  getQueryParams?: () => { keyword?: string; status?: string; customer_id?: number };
}

/**
 * 销售合同流程操作方法集合
 */
export function useScProc(refresh: RefreshCallbacks) {
  /**
   * 审批通过（draft → active，仅 draft 可审）：理由必填，先经 promptApprovalReason(true) 采集再提交，
   * 取消采集框即中止整条链（不是失败，不弹错误）。
   * 端点 POST /sales/sales-contracts/{id}/approve，理由落 sales_contracts.approval_reason 列；
   * 拒绝走独立端点（见 handleReject），禁止用本端点兼职放行拒绝。
   * 端点成功出参是含记录 ID 的后端拼接文案 ⇒ 不外显，提示一律走 i18n。
   */
  const handleApprove = async (row: SalesContract) => {
    const approvalReason = await promptApprovalReason(true);
    if (approvalReason === null) return;
    try {
      await approveSalesContract(row.id, { approval_reason: approvalReason });
      msg.success('approveSuccess');
      await refresh.getList();
    } catch (error: unknown) {
      logger.error(i18n.global.t('salesContract.log.approvePassFailed'), error);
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
  const handleSubmitForApproval = (row: SalesContract) => handleApprove(row);

  /**
   * 审批拒绝（draft → rejected 终态，与作废 cancelled 语义不可互替，仅 draft 可拒）：
   * 理由必填，先经 promptRejectReason() 采集再提交，取消采集框即中止整条链。
   * 端点 POST /sales/sales-contracts/{id}/reject（与 approve 各自独立），
   * 理由落 sales_contracts.rejected_reason 列。
   * 端点成功出参是含记录 ID 的后端拼接文案 ⇒ 不外显，提示一律走 i18n。
   */
  const handleReject = async (row: SalesContract) => {
    const reason = await promptRejectReason();
    if (reason === null) return;
    try {
      await rejectSalesContract(row.id, { reason });
      msg.success('rejectSuccess');
      await refresh.getList();
    } catch (error: unknown) {
      logger.error(i18n.global.t('salesContract.log.approveRejectFailed'), error);
      if (!isGlobalErrorShown(error)) {
        msg.error('rejectFailed');
      }
    }
  };

  /** Cancel through the persisted state transition; retain historical orders and amounts. */
  const handleCancel = async (row: SalesContract) => {
    try {
      await ElMessageBox.confirm(
        tr('salesContract.proc.cancelConfirm'),
        tr('salesContract.proc.cancelTitle'),
        { type: 'warning' }
      );
      const reason = await promptCancelReason();
      if (reason === null) return;
      await cancelSalesContract(row.id, reason);
      logger.info(tr('salesContract.proc.cancelSuccess'), { contractId: row.id });
      msg.success('cancelSuccess');
      await refresh.getList();
    } catch (error: unknown) {
      if (isDialogDismissal(error)) return;
      logger.error(tr('salesContract.log.cancelFailed'), error);
      if (!isGlobalErrorShown(error)) msg.error('cancelFailed');
    }
  };

  /** 执行 */
  const handleExecute = async (row: SalesContract) => {
    // 后端执行请求必填 execution_type/execution_amount（无执行日期字段）。
    // execution_type 后端强校验，仅接受 delivery（出库）/ payment（收款）。
    const form = await promptContractExecute(
      [
        { value: 'delivery', label: i18n.global.t('actionForm.executeTypeDelivery') },
        { value: 'payment', label: i18n.global.t('actionForm.executeTypePayment') },
      ],
      false
    );
    if (!form) return;
    try {
      await executeSalesContract(row.id, {
        execution_type: form.execution_type,
        execution_amount: form.execution_amount,
        remark: form.remark,
      });
      msg.success('executeSuccess');
      await refresh.getList();
    } catch (error: unknown) {
      const errMsg = error instanceof Error ? error.message : String(error);
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(errMsg || msg.translate('executeFailed'));
      }
    }
  };

  /** 删除：确认框标题与按钮文案走 i18n（common.message.confirmTitle 与既有各域确认框同源） */
  const handleDelete = async (row: SalesContract) => {
    try {
      await ElMessageBox.confirm(
        tr('salesContract.proc.deleteConfirm'),
        tr('common.message.confirmTitle'),
        { type: 'warning' }
      );
      await deleteSalesContract(row.id);
      msg.success('deleteSuccess');
      await refresh.getList();
    } catch (error: unknown) {
      if (!isDialogDismissal(error)) {
        const errMsg = error instanceof Error ? error.message : String(error);
        if (!isGlobalErrorShown(error)) {
          ElMessage.error(errMsg || msg.translate('deleteFailed'));
        }
      }
    }
  };

  /** Load the persisted contract and its items before presenting a text-only preview. */
  const handleView = async (row: SalesContract) => {
    try {
      const [contract, items] = await Promise.all([
        getSalesContract(row.id),
        getSalesContractItems(row.id),
      ]);
      const columns: { key: keyof SalesContractItem; labelKey: string }[] = [
        { key: 'product_name', labelKey: 'salesContract.form.colProductName' },
        { key: 'product_spec', labelKey: 'salesContract.proc.labelProductSpec' },
        { key: 'unit', labelKey: 'salesContract.form.colUnit' },
        { key: 'quantity', labelKey: 'salesContract.form.colQuantity' },
        { key: 'unit_price', labelKey: 'salesContract.form.colUnitPrice' },
        { key: 'amount', labelKey: 'salesContract.proc.thAmount' },
        { key: 'delivery_date', labelKey: 'salesContract.proc.labelDeliveryDate' },
        { key: 'remarks', labelKey: 'salesContract.form.labelRemarks' },
      ];
      const preview = h('div', { style: { maxHeight: '65vh', overflow: 'auto' } }, [
        buildScContractDetailMessage(contract.data),
        h('h3', tr('salesContract.form.contractItems')),
        items.data.length === 0
          ? h('p', tr('salesContract.proc.noItems'))
          : h('table', { style: { borderCollapse: 'collapse', width: '100%' } }, [
              h('thead', [
                h(
                  'tr',
                  columns.map(column => h('th', tr(column.labelKey)))
                ),
              ]),
              h(
                'tbody',
                items.data.map(item =>
                  h(
                    'tr',
                    { key: item.id },
                    columns.map(column =>
                      h(
                        'td',
                        {
                          style: {
                            border: '1px solid var(--el-border-color)',
                            padding: '4px',
                            whiteSpace: 'pre-wrap',
                          },
                        },
                        item[column.key] == null ? '-' : String(item[column.key])
                      )
                    )
                  )
                )
              ),
            ]),
      ]);
      logger.info(tr('salesContract.proc.previewLoaded'), {
        contractId: row.id,
        itemCount: items.data.length,
      });
      await ElMessageBox.alert(preview, tr('salesContract.proc.detailTitle'), {
        confirmButtonText: tr('common.close'),
      });
    } catch (error) {
      if (isDialogDismissal(error)) return;
      logger.error(tr('salesContract.proc.previewFailed'), error);
      if (!isGlobalErrorShown(error)) ElMessage.error(tr('salesContract.proc.previewFailed'));
    }
  };

  /** 打印当前列表 */
  const handlePrint = (contractList: { value: SalesContract[] } | SalesContract[]) => {
    const list = Array.isArray(contractList) ? contractList : contractList.value;
    const printWindow = window.open('', '_blank');
    if (!printWindow) {
      msg.error('printWindowBlocked');
      return;
    }
    const rows = list
      .map(
        (item: SalesContract) => `
      <tr>
        <td>${escapeHtml(item.contract_no)}</td>
        <td>${escapeHtml(item.contract_name)}</td>
        <td>${escapeHtml(item.customer_name)}</td>
        <td style="text-align:right">${fmtContractAmount(item.total_amount)}</td>
        <td>${escapeHtml(item.signed_date || '-')}</td>
        <td>${escapeHtml(getStatusLabel(item.status))}</td>
      </tr>
    `
      )
      .join('');
    const now = new Date().toISOString().split('T')[0];
    // 打印页标题、表头与统计行全部走 i18n（salesContract.proc.*），静态文案也过 escapeHtml 统一口径
    const docTitle = escapeHtml(tr('salesContract.proc.printDocTitle'));
    printWindow.document.write(`
      <html><head><meta charset="utf-8"><title>${docTitle}</title>
      <style>
        @media print { @page { size: landscape; } }
        body { font-family: "Microsoft YaHei", sans-serif; font-size: 12px; }
        h1 { text-align: center; }
        table { width: 100%; border-collapse: collapse; margin-top: 12px; }
        th, td { border: 1px solid #333; padding: 6px 8px; }
        th { background: #f5f5f5; }
        .meta { text-align: center; color: #666; font-size: 11px; }
      </style></head><body>
      <h1>${docTitle}</h1>
      <div class="meta">${escapeHtml(tr('salesContract.proc.printDateLabel'))}: ${escapeHtml(now)} | ${escapeHtml(tr('salesContract.proc.printTotalLabel', { count: list.length }))}</div>
      <table>
        <thead><tr><th>${escapeHtml(tr('salesContract.proc.thContractNo'))}</th><th>${escapeHtml(tr('salesContract.proc.thContractName'))}</th><th>${escapeHtml(tr('salesContract.proc.thCustomer'))}</th><th>${escapeHtml(tr('salesContract.proc.thAmount'))}</th><th>${escapeHtml(tr('salesContract.proc.thSignedDate'))}</th><th>${escapeHtml(tr('salesContract.proc.thStatus'))}</th></tr></thead>
        <tbody>${rows}</tbody>
      </table>
      </body></html>
    `);
    printWindow.document.close();
    printWindow.onload = () => printWindow.print();
  };

  /**
   * 导出 Excel（统一 xlsx，禁止 CSV 交付）：
   * 调用后端 GET /sales/sales-contracts/export（后端注入水印 + 异步审计日志），
   * 透传当前列表筛选条件（keyword/status/customer_id），与列表同口径。
   */
  const handleExport = async () => {
    const filters = refresh.getQueryParams?.() ?? {};
    const params: Record<string, unknown> = {
      keyword: filters.keyword || undefined,
      status: filters.status || undefined,
      customer_id: filters.customer_id,
    };
    await exportFromBackend('/sales/sales-contracts/export', params, 'sales_contracts_export');
  };

  /** 打印销售合同盖章版：真实合同与明细数据 + 产品档案独立列（编号/成分/克重/幅宽）+ 全部条款 + 签署盖章栏 */
  const handlePrintStamped = async (row: SalesContract) => {
    try {
      const [contract, items] = await Promise.all([
        getSalesContract(row.id),
        getSalesContractItems(row.id),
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
            logAuxLoadFailure(tr('salesContract.stampPrint.logProductFailed'), e);
          }
        })
      );

      const fmtMetric = (value: string | number | null | undefined) =>
        value == null || value === '' ? '-' : String(Number(value));
      const esc = (value: string | null | undefined) => escapeHtml(value ?? '-');
      const escMetric = (value: string | number | null | undefined) => escapeHtml(fmtMetric(value));
      const cells = (values: (string | number | null | undefined)[]) =>
        `<tr>${values.map(v => `<td>${escMetric(v)}</td>`).join('')}</tr>`;

      const itemRows =
        items.data.length === 0
          ? `<tr><td colspan="10">${escapeHtml(tr('salesContract.proc.noItems'))}</td></tr>`
          : items.data
              .map(item => {
                const product = item.product_id != null ? products.get(item.product_id) : undefined;
                return cells([
                  item.product_name || product?.product_name,
                  product?.product_code,
                  product?.fabric_composition,
                  product?.gram_weight,
                  product?.width,
                  item.quantity,
                  item.unit,
                  item.unit_price,
                  item.amount,
                  item.delivery_date,
                ]);
              })
              .join('');

      const clauses: [string, string | null][] = [
        [tr('salesContract.proc.labelQualityTerms'), contract.data.quality_terms],
        [tr('salesContract.proc.labelBreachLiability'), contract.data.breach_liability],
        [tr('salesContract.proc.labelDisputeResolution'), contract.data.dispute_resolution],
        [tr('salesContract.proc.labelPerformancePeriod'), contract.data.performance_period],
      ];
      const clauseHTML = clauses
        .map(([label, value]) => `<p><strong>${escapeHtml(label)}：</strong>${esc(value)}</p>`)
        .join('');

      const html = `<!DOCTYPE html>
<html><head><meta charset="utf-8"><title>${escapeHtml(tr('salesContract.stampPrint.title'))}</title>
<style>
  @page { size: A4 portrait; margin: 16mm; }
  body { font-family: sans-serif; font-size: 12px; color: #222; }
  h1 { text-align: center; font-size: 18px; margin-bottom: 16px; }
  .meta p { margin: 4px 0; }
  table { width: 100%; border-collapse: collapse; margin: 14px 0; }
  th, td { border: 1px solid #333; padding: 6px 4px; text-align: left; }
  th { background: #f5f5f5; }
  .clauses { margin: 14px 0; }
  .sign { display: flex; justify-content: space-between; margin-top: 36px; }
  .sign div { width: 44%; border-top: 1px solid #333; padding-top: 8px; }
</style></head><body>
  <h1>${escapeHtml(tr('salesContract.stampPrint.title'))}</h1>
  <div class="meta">
    <p><strong>${escapeHtml(tr('salesContract.proc.labelContractNo'))}：</strong>${esc(contract.data.contract_no)} | 
       <strong>${escapeHtml(tr('salesContract.proc.labelContractName'))}：</strong>${esc(contract.data.contract_name)}</p>
    <p><strong>${escapeHtml(tr('salesContract.proc.labelCustomer'))}：</strong>${esc(contract.data.customer_name)}</p>
    <p><strong>${escapeHtml(tr('salesContract.proc.labelSignedDate'))}：</strong>${esc(contract.data.signed_date)} | 
       <strong>${escapeHtml(tr('salesContract.proc.labelEffectiveDate'))}：</strong>${esc(contract.data.effective_date)} | 
       <strong>${escapeHtml(tr('salesContract.proc.labelExpiryDate'))}：</strong>${esc(contract.data.expiry_date)}</p>
    <p><strong>${escapeHtml(tr('salesContract.proc.labelTotalAmount'))}：</strong>${escapeHtml(fmtContractAmount(contract.data.total_amount))}</p>
    <p><strong>${escapeHtml(tr('salesContract.proc.labelPaymentTerms'))}：</strong>${esc(contract.data.payment_terms)} | 
       <strong>${escapeHtml(tr('salesContract.proc.labelPaymentMethod'))}：</strong>${esc(contract.data.payment_method)}</p>
    <p><strong>${escapeHtml(tr('salesContract.proc.labelDeliveryDate'))}：</strong>${esc(contract.data.delivery_date)} | 
       <strong>${escapeHtml(tr('salesContract.proc.labelDeliveryLocation'))}：</strong>${esc(contract.data.delivery_location)}</p>
  </div>
  <h3>${escapeHtml(tr('salesContract.form.contractItems'))}</h3>
  <table>
    <thead><tr>
      <th>${escapeHtml(tr('salesContract.form.colProductName'))}</th>
      <th>${escapeHtml(tr('salesContract.stampPrint.colProductCode'))}</th>
      <th>${escapeHtml(tr('salesContract.stampPrint.colComposition'))}</th>
      <th>${escapeHtml(tr('salesContract.stampPrint.colGramWeight'))}</th>
      <th>${escapeHtml(tr('salesContract.stampPrint.colWidth'))}</th>
      <th>${escapeHtml(tr('salesContract.form.colQuantity'))}</th>
      <th>${escapeHtml(tr('salesContract.form.colUnit'))}</th>
      <th>${escapeHtml(tr('salesContract.form.colUnitPrice'))}</th>
      <th>${escapeHtml(tr('salesContract.proc.thAmount'))}</th>
      <th>${escapeHtml(tr('salesContract.proc.labelDeliveryDate'))}</th>
    </tr></thead>
    <tbody>${itemRows}</tbody>
  </table>
  <h3>${escapeHtml(tr('salesContract.stampPrint.clauseTitle'))}</h3>
  <div class="clauses">${clauseHTML}</div>
  <div class="sign">
    <div>${escapeHtml(tr('salesContract.stampPrint.partyA'))}<br>${escapeHtml(tr('salesContract.stampPrint.signDate'))}：____-__-__</div>
    <div>${escapeHtml(tr('salesContract.stampPrint.partyB'))}<br>${escapeHtml(tr('salesContract.stampPrint.signDate'))}：____-__-__</div>
  </div>
</body></html>`;

      const printWindow = window.open('', '_blank');
      if (!printWindow) {
        msg.error('printWindowBlocked');
        return;
      }
      printWindow.document.write(html);
      printWindow.document.close();
      printWindow.onload = () => printWindow.print();
      logger.info(tr('salesContract.stampPrint.logPrinted'), { id: row.id });
      msg.printOpened();
    } catch (e: unknown) {
      const err = e as { message?: string };
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(err.message || tr('salesContract.stampPrint.printFailed'));
      }
    }
  };

  return {
    handleSubmitForApproval,
    handleApprove,
    handleReject,
    handleExecute,
    handleCancel,
    handleDelete,
    handleView,
    handlePrint,
    handlePrintStamped,
    handleExport,
  };
}
