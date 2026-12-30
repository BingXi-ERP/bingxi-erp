/**
 * useVchrLstProc.ts - 凭证列表流程操作 composable
 * 封装凭证打印、导出、审核、记账、反记账、删除等流程性方法
 */
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { ElMessage, ElMessageBox } from 'element-plus';
import { msg } from '@/utils/message';
import { logger } from '@/utils/logger';
import { i18n } from '@/i18n';
import { isDialogDismissal } from '@/utils/monitor';
import printJS from 'print-js';
import { printTableOnAndroid } from '@/utils/print';
import {
  deleteVoucher,
  submitVoucher,
  approveVoucher,
  postVoucher,
  unpostVoucher,
  type VoucherEntity,
} from '@/api/voucher';
import { getStatusLabel } from './vchrLstFmts';
import { exportFromBackend } from '@/utils/export';

/** 接收的列表数据（支持 ref 和 plain value） */
type ContractListLike = { value: VoucherEntity[] } | VoucherEntity[];

/**
 * 创建凭证流程操作方法集合
 * @param tableData 列表 ref 或 plain value
 * @param loadData 重新拉取列表方法
 */
export function useVchrLstProc(tableData: ContractListLike, loadData: () => Promise<void>) {
  /** 取出底层数组（兼容 ref 和 plain value） */
  const getList = (): VoucherEntity[] => {
    return Array.isArray(tableData) ? tableData : tableData.value;
  };

  /** 打印当前列表 */
  const printTitle = i18n.global.t('voucher.voucherListTable.printTitle');

  const handlePrint = async () => {
    const list = getList();
    // P0 修复：打印列仅保留后端列表真实返回的 voucher::Model 键
    //（type/description/total_debit/total_credit 为前端自创键，打印恒为 undefined/NaN，已移除）
    const printData = list.map((item, index) => ({
      序号: index + 1,
      凭证号: item.voucher_no,
      日期: item.voucher_date,
      类型: item.voucher_type,
      状态: getStatusLabel(item.status),
    }));
    if (
      await printTableOnAndroid({
        title: printTitle,
        rows: printData,
        columns: Object.keys(printData[0] || {}),
        documentKey: 'voucher',
      })
    )
      return;
    printJS({
      printable: printData,
      properties: Object.keys(printData[0] || {}) as string[],
      type: 'json',
      header: printTitle,
      style: 'padding: 20px; font-size: 14px;',
      headerStyle: 'font-size: 18px; font-weight: bold; margin-bottom: 20px;',
      gridHeaderStyle: 'font-weight: bold; background-color: var(--bx-bg-subtle);',
      gridStyle: 'border-collapse: collapse; width: 100%;',
    } as never);
  };

  /** 导出 Excel（规则 3：禁止 CSV 作为最终交付格式） */
  const handleExport = () => {
    exportFromBackend('/vouchers/export', {}, i18n.global.t('voucher.voucherListTable.exportName'));
  };

  /** 删除凭证 */
  const handleDelete = async (row: VoucherEntity) => {
    if (row.status === 'posted') {
      msg.warning('postedVoucherCannotDelete');
      return;
    }
    try {
      await ElMessageBox.confirm(
        i18n.global.t('voucher.voucherListTable.deleteConfirm'),
        i18n.global.t('common.message.confirmTitle'),
        {
          type: 'warning',
        }
      );
      await deleteVoucher(row.id!);
      msg.success('deleteSuccess');
      await loadData();
    } catch (error) {
      msg.info('deleteCancelled');
    }
  };

  /**
   * 提交凭证（状态机 draft→submitted）。
   * 后端门：voucher_ops/workflow.rs::submit 要求 VOUCHER_DRAFT；
   * review（审核）门为 VOUCHER_SUBMITTED ⇒ 草稿行必须先经本端点提交才可审核。
   * 路由：POST /vouchers/:id/submit（routes/finance.rs，submit_voucher handler 已挂载）。
   */
  const handleDraftSubmit = async (row: VoucherEntity) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('voucher.voucherListTable.submitConfirmContent'),
        msg.translate('confirmTitle'),
        { type: 'warning' }
      );
      await submitVoucher(row.id!);
      msg.success('submitSuccess');
      await loadData();
    } catch (error) {
      // 弹窗取消/关闭不是错误；接口失败必须显式报错（不静默吞）
      if (isDialogDismissal(error)) {
        msg.info('operationCancelled');
        return;
      }
      const err = error as Error;
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(err.message || msg.translate('submitFailed'));
      }
    }
  };

  /** 审核凭证 */
  const handleApprove = async (row: VoucherEntity) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('voucher.voucherListTable.approveConfirm'),
        i18n.global.t('common.message.confirmTitle'),
        {
          type: 'warning',
        }
      );
      await approveVoucher(row.id!);
      msg.success('auditSuccess');
      await loadData();
    } catch (error) {
      msg.info('operationCancelled');
    }
  };

  /** 记账凭证 */
  const handlePost = async (row: VoucherEntity) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('voucher.voucherListTable.postConfirm'),
        i18n.global.t('common.message.confirmTitle'),
        {
          type: 'warning',
        }
      );
      await postVoucher(row.id!);
      msg.success('bookSuccess');
      await loadData();
    } catch (error) {
      msg.info('operationCancelled');
    }
  };

  /** 反记账 */
  const handleUnpost = async (row: VoucherEntity) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('voucher.voucherListTable.unpostConfirm'),
        i18n.global.t('common.message.confirmTitle'),
        {
          type: 'warning',
        }
      );
      const result = await unpostVoucher(row.id!);
      row.status = result.data.status;
      await loadData();
      logger.info('Voucher unposted and verified', { id: row.id });
      msg.success('unbookSuccess');
    } catch (error) {
      if (isDialogDismissal(error)) return;
      logger.error('Voucher unpost failed', { id: row.id, error });
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(error instanceof Error ? error.message : msg.translate('operationFailed'));
      }
    }
  };

  return {
    handlePrint,
    handleExport,
    handleDelete,
    handleDraftSubmit,
    handleApprove,
    handlePost,
    handleUnpost,
  };
}
