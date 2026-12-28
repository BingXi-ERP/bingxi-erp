/**
 * usePrdProc.ts - 生产管理流程操作 composable
 * 任务编号: P14 批 2 I-3 （拆分原 production/index.vue）
 * 封装状态变更 / 导出 CSV / 打印等流程性方法
 * 行为完全保持一致（仅结构重构）
 *
 * 设计说明：通过 callbacks 接收 usePrd 的状态引用（Reactive 包装层）；
 * 由于 usePrd 返回 reactive({...})，父组件传入 prd.data 等会自动解包为值
 */
import { isDialogDismissal } from '@/utils/monitor';
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { reactive } from 'vue';
import { ElMessage, ElMessageBox } from 'element-plus';
import { msg } from '@/utils/message';
import { i18n } from '@/i18n';
import {
  deleteProductionOrder,
  updateProductionOrderStatus,
  submitProductionOrder,
  approveProductionOrder,
  reportProductionProgress,
  getProductionOrderLogs,
  type ProductionOrder,
} from '@/api/production';
import { getStatusLabel } from './prdFmts';
import { escapeHtml } from '@/utils/print';
// V15  修复（Batch 475c）：导出改用后端带水印 xlsx 接口
// 后端 GET /production-orders/orders/export 已就绪（含行级数据权限 + 异步审计日志 + 水印）
import { exportFromBackend } from '@/utils/export';

/**
 * 流程回调（接收 usePrd 返回的状态，自动解包后的值类型）
 *
 * V15  修复（Batch 475c）：新增 getQueryParams，用于导出时传递列表筛选条件
 * 保证导出数据与当前列表筛选一致（status/product_id）
 */
interface PrdCallbacks {
  // 列表数据
  data: ProductionOrder[];
  // 刷新列表
  refresh: () => Promise<void>;
  // V15  修复（Batch 475c）：获取当前筛选条件（status/product_id），用于导出
  getQueryParams?: () => { status?: string; product_id?: number };
}

/**
 * 生产管理流程操作方法集合
 */
export function usePrdProc(cb: PrdCallbacks) {
  /** 状态变更 */
  const handleStatusChange = async (row: ProductionOrder, status: string) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('production.table.confirmStatusChange', {
          orderNo: row.order_no,
          status: getStatusLabel(status),
        }),
        i18n.global.t('production.table.titleConfirm'),
        { type: 'warning' }
      );
      await updateProductionOrderStatus(row.id, status);
      msg.success('statusUpdateSuccess');
      await cb.refresh();
    } catch (e: unknown) {
      if (!isDialogDismissal(e) && !isGlobalErrorShown(e)) {
        const err = e as { message?: string };
        ElMessage.error(err.message || msg.translate('statusUpdateFailed'));
      }
    }
  };

  /** 删除订单 */
  const handleDelete = async (row: ProductionOrder) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('production.table.confirmDelete', { orderNo: row.order_no }),
        i18n.global.t('production.table.titleDeleteConfirm'),
        {
          type: 'warning',
          confirmButtonText: i18n.global.t('production.form.buttonConfirm'),
          cancelButtonText: i18n.global.t('production.form.buttonCancel'),
        }
      );
      await deleteProductionOrder(row.id);
      msg.success('deleteSuccess');
      await cb.refresh();
    } catch (e: unknown) {
      if (!isDialogDismissal(e) && !isGlobalErrorShown(e)) {
        const err = e as { message?: string };
        ElMessage.error(err.message || msg.translate('deleteFailed'));
      }
    }
  };

  /**
   * 导出 Excel（V15  修复 Batch 475c）
   *
   * 规则 3：导出统一使用 xlsx 格式（禁止 CSV 作为最终交付格式）
   * 改为调用后端 GET /production/production-orders/orders/export，后端注入水印 + 行级数据权限 + 异步审计日志
   * 传入当前列表筛选条件（status/product_id），保证导出与列表一致
   */
  const handleExport = async () => {
    if (cb.data.length === 0) {
      msg.warning('noDataToExport');
      return;
    }
    const filters = cb.getQueryParams?.() ?? {};
    const params: Record<string, unknown> = {
      status: filters.status || undefined,
      product_id: filters.product_id,
    };
    await exportFromBackend(
      '/production/production-orders/orders/export',
      params,
      'production_orders_export'
    );
  };

  /** 打印 */
  const handlePrint = () => {
    const printWindow = window.open('', '_blank');
    if (!printWindow) {
      msg.error('printWindowBlocked');
      return;
    }
    const rows = cb.data
      .map(
        (item: ProductionOrder) => `
    <tr>
      <td>${escapeHtml(item.order_no)}</td><td>${escapeHtml(item.product_name || '-')}</td>
      <td style="text-align:right">${escapeHtml(item.planned_quantity)}</td>
      <td style="text-align:right">${escapeHtml(item.actual_quantity || '-')}</td>
      <td>${escapeHtml(item.planned_start_date?.substring(0, 10) || '-')}</td>
      <td>${escapeHtml(item.planned_end_date?.substring(0, 10) || '-')}</td>
      <td>${escapeHtml(getStatusLabel(item.status))}</td><td>${escapeHtml(item.priority)}</td>
    </tr>
  `
      )
      .join('');
    printWindow.document
      .write(`<html><head><meta charset="utf-8"><title>${i18n.global.t('production.table.printTitle')}</title>
    <style>@media print{@page{size:landscape;}}body{font-family:"Microsoft YaHei",sans-serif;font-size:12px;}h1{text-align:center;}table{width:100%;border-collapse:collapse;margin-top:12px;}th,td{border:1px solid #333;padding:6px 8px;}th{background:#f5f5f5;}.meta{text-align:center;color:#666;font-size:11px;}</style></head><body>
    <h1>${i18n.global.t('production.table.printHeader')}</h1><div class="meta">${i18n.global.t('production.table.printDate')}: ${new Date().toISOString().split('T')[0]} | ${i18n.global.t('production.table.printCount', { count: cb.data.length })}</div>
    <table><thead><tr><th>${i18n.global.t('production.table.colOrderNo')}</th><th>${i18n.global.t('production.table.colProductName')}</th><th>${i18n.global.t('production.table.colPlannedQuantity')}</th><th>${i18n.global.t('production.table.colActualQuantity')}</th><th>${i18n.global.t('production.table.colScheduledStart')}</th><th>${i18n.global.t('production.table.colScheduledEnd')}</th><th>${i18n.global.t('production.table.colStatus')}</th><th>${i18n.global.t('production.table.colPriority')}</th></tr></thead><tbody>${rows}</tbody></table></body></html>`);
    printWindow.document.close();
    printWindow.onload = () => printWindow.print();
  };

  // ===== 提交审批（DRAFT → PENDING_APPROVAL） =====
  const handleSubmitForApproval = async (row: ProductionOrder) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('production.table.confirmSubmitApproval', { orderNo: row.order_no }),
        i18n.global.t('production.table.titleSubmitApproval'),
        {
          type: 'warning',
        }
      );
      await submitProductionOrder(row.id);
      ElMessage.success(i18n.global.t('production.table.msgSubmitApprovalSuccess'));
      await cb.refresh();
    } catch (error) {
      if (!isDialogDismissal(error) && !isGlobalErrorShown(error)) {
        ElMessage.error(
          (error as Error).message || i18n.global.t('production.table.msgSubmitApprovalFailed')
        );
      }
    }
  };

  // ===== 审批（PENDING_APPROVAL → SCHEDULED / REJECTED） =====
  const handleApproveOrder = async (row: ProductionOrder, approved: boolean) => {
    let opinion: string | undefined;
    try {
      if (approved) {
        await ElMessageBox.confirm(
          i18n.global.t('production.table.confirmApprove', { orderNo: row.order_no }),
          i18n.global.t('production.table.titleApprove'),
          {
            type: 'warning',
          }
        );
      } else {
        const { value } = await ElMessageBox.prompt(
          i18n.global.t('production.table.promptRejectReason'),
          i18n.global.t('production.table.titleReject', { orderNo: row.order_no }),
          {
            type: 'warning',
            inputPattern: /\S+/,
            inputErrorMessage: i18n.global.t('production.table.errRejectReasonRequired'),
          }
        );
        opinion = value;
      }
      await approveProductionOrder(row.id, { approved, opinion });
      ElMessage.success(
        approved
          ? i18n.global.t('production.table.msgApproved')
          : i18n.global.t('production.table.msgRejected')
      );
      await cb.refresh();
    } catch (error) {
      if (!isDialogDismissal(error) && !isGlobalErrorShown(error)) {
        ElMessage.error(
          (error as Error).message || i18n.global.t('production.table.msgApproveFailed')
        );
      }
    }
  };

  // ===== 汇报生产进度（IN_PROGRESS 态） =====
  const handleProgressReport = async (row: ProductionOrder) => {
    let completed = '';
    try {
      const r1 = await ElMessageBox.prompt(
        i18n.global.t('production.table.promptProgress'),
        i18n.global.t('production.table.titleReportProgress', { orderNo: row.order_no }),
        {
          inputPattern: /^\d+(\.\d+)?$/,
          inputErrorMessage: i18n.global.t('production.table.errProgressInvalid'),
        }
      );
      completed = r1.value;
      const r2 = await ElMessageBox.prompt(
        i18n.global.t('production.table.promptRemark'),
        i18n.global.t('production.table.titleReportProgress', { orderNo: row.order_no }),
        {
          inputValidator: () => true,
        }
      );
      // 键名对齐后端 UpdateProgressRequest（actual_quantity / remarks）。
      // 次品数量后端无列可存，故此处不再采集——详见交付报告的能力缺口说明。
      await reportProductionProgress(row.id, {
        actual_quantity: Number(completed),
        remarks: r2.value || undefined,
      });
      ElMessage.success(i18n.global.t('production.table.msgProgressReported'));
      await cb.refresh();
    } catch (error) {
      if (!isDialogDismissal(error) && !isGlobalErrorShown(error)) {
        ElMessage.error(
          (error as Error).message || i18n.global.t('production.table.msgProgressFailed')
        );
      }
    }
  };

  // ===== 查看操作日志（getProductionOrderLogs） =====
  const handleViewLogs = async (row: ProductionOrder) => {
    try {
      const res = await getProductionOrderLogs(row.id);
      const logs = res.data.logs;
      const text =
        logs.length === 0
          ? i18n.global.t('production.table.noLogs')
          : logs
              .map(
                l =>
                  `[${l.created_at ?? '-'}] ${l.operation_type ?? l.action} - ` +
                  `${l.username ?? i18n.global.t('production.audit.unknownOperator')}${l.description ? `：${l.description}` : ''}`
              )
              .join('\n');
      ElMessageBox.alert(
        text,
        i18n.global.t('production.table.logsDialogTitle', { orderNo: row.order_no }),
        {
          customStyle: { whiteSpace: 'pre-wrap' },
        }
      );
    } catch (error) {
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error as Error).message || i18n.global.t('production.table.logsLoadFailed')
        );
      }
    }
  };

  // 使用 reactive 包装，访问字段时自动解包 ref
  return reactive({
    handleStatusChange,
    handleDelete,
    handleExport,
    handlePrint,
    handleSubmitForApproval,
    handleApproveOrder,
    handleProgressReport,
    handleViewLogs,
  });
}
