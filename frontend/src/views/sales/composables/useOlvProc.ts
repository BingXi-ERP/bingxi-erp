/**
 * useOlvProc.ts - 销售订单列表流程操作 composable
 * 封装销售订单审批/取消/发货/表单提交等业务流程
 */
import { ElMessage, ElMessageBox } from 'element-plus';
import { ref } from 'vue';
import { i18n } from '@/i18n';
import {
  approveSalesOrder,
  cancelSalesOrder,
  updateSalesOrder,
  createSalesOrder,
  deleteSalesOrder,
  submitSalesOrder,
  rejectSalesOrder,
  getSalesDeliveryList,
  getSalesOrderStatistics,
  generateSalesOrderNo,
  shipSalesOrder,
  type SalesOrder,
} from '@/api/sales';
import type { OrderForm, OrderItemForm } from './useOlv';
import { logger } from '@/utils/logger';
import { msg } from '@/utils/message';
import { isDialogDismissal } from '@/utils/monitor';
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { promptApprovalReason, promptRejectReason } from '@/composables/useActionPrompts';
import type { CreateSalesOrderPayload, SalesOrderItemPayload, SalesShipItem } from '@/api/sales';

/** 刷新回调 */
interface RefreshCallbacks {
  refresh: () => Promise<void>;
}

/** 发货对话框表单中与出库四维扣减相关的字段（与 useOlv deliveryForm 结构兼容） */
interface SalesShipForm {
  order_id: number;
  /** 发货日期（YYYY-MM-DD 串，el-date-picker value-format 口径；未选为空串不下发） */
  delivery_date?: string;
  items: {
    product_id: number;
    deliver_quantity: number;
    color_no: string;
    dye_lot_no: string;
    batch_no: string;
    /** 匹号：染色布必填，白坯为空串（提交时省略该键，不发空串占位） */
    piece_no: string;
    /** 锁定的库存行 ID：选中库存行时携带，提交时透传给后端限定扣减行 */
    stock_id?: number;
  }[];
}

/**
 * 销售订单列表流程操作方法集合
 */
export function useOlvProc(refresh: RefreshCallbacks) {
  // 订单保存/更新在途：建单是单请求，但网络往返期间按钮不锁会落下两张同内容订单
  const submitting = ref(false);

  /** 审批通过（pending → approved）：理由选填，先经 promptApprovalReason(false) 采集，取消即中止；留空时省略键，sales_orders.approval_reason 列写 NULL（不伪造空串）。 */
  const handleApprove = async (row: SalesOrder) => {
    const approvalReason = await promptApprovalReason(false);
    if (approvalReason === null) return;
    try {
      await approveSalesOrder(row.id, approvalReason);
      msg.success('approveSuccess');
      await refresh.refresh();
    } catch (error) {
      if (isDialogDismissal(error)) return;
      const err = error as { message?: string };
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(err.message || msg.translate('operationFailed'));
      }
    }
  };

  /** 取消订单 */
  const handleCancel = async (row: SalesOrder) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('sales.table.cancelConfirm'),
        i18n.global.t('common.confirm'),
        { type: 'warning' }
      );
      await cancelSalesOrder(row.id);
      msg.success('cancelSuccess');
      await refresh.refresh();
    } catch (error) {
      if (!isDialogDismissal(error)) {
        const err = error as { message?: string };
        if (!isGlobalErrorShown(error)) {
          ElMessage.error(err.message || msg.translate('operationFailed'));
        }
      }
    }
  };

  /**
   * 明细行 → 后端 SalesOrderItemRequest 契约映射：
   * product_id/quantity/unit_price 非 Option 必填；color_no 空串=白坯布为业务语义，按原样透传；
   * quantity_tolerance_pct 未填=null（后端 Option，走默认解析：品类>全局）。
   * id/product_name/product_code/unit/subtotal 为响应/表单派生列，不在请求契约，不下发。
   */
  const toItemPayload = (it: OrderItemForm): SalesOrderItemPayload => ({
    product_id: it.product_id as number,
    quantity: it.quantity,
    // 重量计价：实际称重（kg）可选，留空则后端按 米数×克重×幅宽(m)÷1000 换算
    ...(it.quantity_kg !== undefined && it.quantity_kg !== null
      ? { quantity_kg: it.quantity_kg }
      : {}),
    unit_price: it.unit_price,
    color_no: it.color_no,
    quantity_tolerance_pct: it.quantity_tolerance_pct ?? null,
  });

  /**
   * 日期入参边界归一：后端 order_date/required_date 为 DateTime<Utc>（serde 仅收 RFC3339），
   * 表单原生 date input 给 'YYYY-MM-DD'、默认值给 Date 对象——统一转 ISO 全串；
   * 非法日期抛 RangeError 暴露给调用方（不静默吞错）。
   */
  const toIsoDateTime = (v: Date | string | undefined): string | undefined =>
    v ? new Date(v).toISOString() : undefined;

  /** 提交订单表单 */
  const handleFormSubmit = async (data: OrderForm) => {
    if (submitting.value) return false;
    submitting.value = true;
    try {
      if (data.id) {
        // 更新契约（后端 UpdateSalesOrderRequest）仅 required_date/status/shipping_address/
        // billing_address/notes/items/expected_updated_at；客户/下单日期/联系人不在其中（编辑这些字段需后端支持，属既有缺口）。
        // expected_updated_at 用装载表单时读回的那一行更新时刻：本轮没读回该行即不参与并发比对。
        await updateSalesOrder(data.id, {
          required_date: toIsoDateTime(data.required_date),
          shipping_address: data.shipping_address || undefined,
          notes: data.notes || undefined,
          expected_updated_at: data.expected_updated_at,
          items: data.items.map(toItemPayload),
        });
        msg.success('updateSuccess');
      } else {
        const payload: CreateSalesOrderPayload = {
          customer_id: data.customer_id as number,
          order_date: toIsoDateTime(data.order_date),
          required_date: toIsoDateTime(data.required_date),
          contact_person: data.contact_person || undefined,
          contact_phone: data.contact_phone || undefined,
          shipping_address: data.shipping_address || undefined,
          notes: data.notes || undefined,
          items: data.items.map(toItemPayload),
        };
        await createSalesOrder(payload);
        msg.success('createSuccess');
      }
      await refresh.refresh();
      return true;
    } catch (error) {
      const err = error as { message?: string };
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(err.message || msg.translate('operationFailed'));
      }
      return false;
    } finally {
      submitting.value = false;
    }
  };

  /**
   * 提交发货（DeliveryDialog 调用）：走真实出库端点 POST /sales/orders/{id}/ship，
   * 后端按"缸号+色号+批次+匹号"四维匹配扣减库存（款号由 product_id 承载；
   * 指定缸不足才显式跨缸回退；白坯免缸号免匹号）。
   * warehouse_code 由调用方从已选仓库带出（后端按编码查仓）。
   */
  const handleDeliverySubmit = async (
    form: SalesShipForm,
    warehouseCode: string
  ): Promise<boolean> => {
    try {
      await shipSalesOrder(form.order_id, {
        order_id: form.order_id,
        warehouse_code: warehouseCode,
        remarks: undefined,
        // 发货日期：已选才下发（空串不发，后端按发货当日落库）
        ...(form.delivery_date ? { delivery_date: form.delivery_date } : {}),
        items: form.items
          .filter(i => i.deliver_quantity > 0)
          .map<SalesShipItem>(i =>
            // 白坯（色号为空）无匹号维度：省略该键而非发空串/占位值
            // 锁定库存行：已选库存行才下发 stock_id，后端扣减候选限定为该行
            i.piece_no
              ? {
                  product_id: i.product_id,
                  quantity: i.deliver_quantity,
                  color_no: i.color_no,
                  dye_lot_no: i.dye_lot_no,
                  batch_no: i.batch_no,
                  piece_no: i.piece_no,
                  ...(i.stock_id ? { stock_id: i.stock_id } : {}),
                }
              : {
                  product_id: i.product_id,
                  quantity: i.deliver_quantity,
                  color_no: i.color_no,
                  dye_lot_no: i.dye_lot_no,
                  batch_no: i.batch_no,
                  ...(i.stock_id ? { stock_id: i.stock_id } : {}),
                }
          ),
      });
      msg.success('shipSuccess');
      await refresh.refresh();
      return true;
    } catch (error) {
      // 响应拦截器已对失败请求外显统一提示（error 带 GLOBAL_ERROR_SHOWN 标记），
      // 此处不再重复弹 toast，避免同一次失败触发两个同文案提示。
      if (!isGlobalErrorShown(error)) {
        const err = error as { message?: string };
        ElMessage.error(err.message || msg.translate('shipFailed'));
      }
      logger.error(i18n.global.t('sales.orderList.log.shipFailed'), error);
      return false;
    }
  };

  /** 提交订单（后端 submit 写入 pending，approve/reject 都以 pending 为前置状态） */
  const handleSubmitOrder = async (row: SalesOrder) => {
    try {
      // 确认框带出单号：销售列表行密集时，用户需要在确认前
      // 核对单号当场发现目标单并非视觉所在行，避免误提交其他单据
      await ElMessageBox.confirm(
        i18n.global.t('sales.table.submitConfirm', { orderNo: row.order_no }),
        i18n.global.t('common.confirm'),
        { type: 'info' }
      );
      await submitSalesOrder(row.id);
      msg.success('submitSuccess');
      await refresh.refresh();
    } catch (error) {
      if (!isDialogDismissal(error)) {
        const err = error as { message?: string };
        if (!isGlobalErrorShown(error)) {
          ElMessage.error(err.message || msg.translate('operationFailed'));
        }
      }
    }
  };

  /** 驳回订单：理由必填，先经 promptRejectReason() 采集再提交，取消即中止；理由落 sales_orders.rejected_reason 专列。 */
  const handleReject = async (row: SalesOrder) => {
    const reason = await promptRejectReason();
    if (reason === null) return;
    try {
      await rejectSalesOrder(row.id, reason);
      msg.success('rejectSuccess');
      await refresh.refresh();
    } catch (error) {
      const err = error as { message?: string };
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(err.message || msg.translate('operationFailed'));
      }
    }
  };

  /** 删除订单（仅草稿态可删） */
  const handleDelete = async (row: SalesOrder) => {
    try {
      await ElMessageBox.confirm(
        i18n.global.t('sales.table.deleteConfirm'),
        i18n.global.t('common.delete'),
        {
          type: 'warning',
        }
      );
      await deleteSalesOrder(row.id);
      msg.success('deleteSuccess');
      await refresh.refresh();
    } catch (error) {
      if (!isDialogDismissal(error)) {
        const err = error as { message?: string };
        if (!isGlobalErrorShown(error)) {
          ElMessage.error(err.message || msg.translate('operationFailed'));
        }
      }
    }
  };

  /** 订单详情（含发货记录回源） */
  const handleDetail = async (row: SalesOrder) => {
    try {
      const res = await getSalesDeliveryList(row.id);
      const list = res.data.items;
      const lines: string[] = [
        i18n.global.t('sales.table.deliveryRecordCount', { count: list.length }),
        ...list.slice(0, 5).map(d => {
          const head = `${d.delivery_no || d.id}（${d.status}）`;
          // 明细行：产品编码/名称、色号、缸号（只保留缸号，不再显示批次号）、匹号、米数、公斤、金额
          const detail = d.items
            .slice(0, 10)
            .map(item =>
              [
                item.product_code,
                item.product_name,
                item.color_no,
                item.dye_lot_no,
                item.piece_no,
                i18n.global.t('sales.table.deliveryMeters', { value: item.quantity }),
                item.quantity_kg
                  ? i18n.global.t('sales.table.deliveryKg', { value: item.quantity_kg })
                  : '',
                item.amount,
              ]
                .filter(part => part !== undefined && part !== null && part !== '')
                .join(' / ')
            );
          if (detail.length === 0) {
            return [head, `  ${i18n.global.t('sales.table.deliveryNoItems')}`].join('\n');
          }
          return [head, ...detail.map(line => `  - ${line}`)].join('\n');
        }),
      ];
      ElMessageBox.alert(
        lines.join('\n'),
        i18n.global.t('sales.table.deliveryDetailTitle', { orderNo: row.order_no }),
        { type: 'info' }
      );
    } catch (error) {
      const err = error as { message?: string };
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(err.message || msg.translate('operationFailed'));
      }
    }
  };

  /** 销售统计汇总（弹窗展示） */
  const handleStatistics = async () => {
    try {
      const res = await getSalesOrderStatistics({});
      const d = (res.data ?? {}) as unknown as Record<string, unknown>;
      const lines = Object.entries(d).map(([k, v]) => `${k}: ${v}`);
      ElMessageBox.alert(
        lines.join('\n') || i18n.global.t('sales.table.statisticsEmpty'),
        i18n.global.t('sales.table.statisticsTitle'),
        { type: 'info' }
      );
    } catch (error) {
      const err = error as { message?: string };
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(err.message || msg.translate('operationFailed'));
      }
    }
  };

  /** 生成订单号（创建表单预填用） */
  const handleGenerateOrderNo = async (): Promise<string> => {
    const res = await generateSalesOrderNo();
    return (res.data as unknown as { order_no?: string; no?: string })?.order_no || '';
  };

  return {
    submitting,
    handleApprove,
    handleCancel,
    handleFormSubmit,
    handleDeliverySubmit,
    handleSubmitOrder,
    handleReject,
    handleDelete,
    handleDetail,
    handleStatistics,
    handleGenerateOrderNo,
  };
}
