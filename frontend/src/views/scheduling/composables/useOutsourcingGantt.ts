/**
 * useOutsourcingGantt.ts - 外发进度甘特核心 composable
 * 任务编号: #1862 第 7 组 C6 生产域外发改造
 * 按发坯/织造/染色/定型/验布/入库六工序展示时间段、加工商、计划/实际起止、
 * 状态、延期天数、完成百分比；数据源复用既有委外加工单与生产订单真实字段，
 * 缺字段显示 '-'，不虚构未落库字段，也不再出现排产/机台/班次等内部生产概念。
 */
import { ref, computed } from 'vue';
import { ElMessage } from 'element-plus';
import { useI18n } from 'vue-i18n';
import { isGlobalErrorShown } from '@/api/request';
import { getOutsourcingOrderList, type OutsourcingOrder } from '@/api/outsourcing';
import { getProductionOrderList, type ProductionOrder } from '@/api/production';
import { getSupplierList } from '@/api/supplier';
import {
  getStageStatusColorKey,
  getStageStatusLabel,
  getStageStatusType,
} from '@/utils/production-stage-status';

export type OutsourcingGanttStageKey =
  'issue' | 'weaving' | 'dyeing' | 'finishing' | 'inspection' | 'warehouse';

export const OUTSOURCING_GANTT_STAGE_KEYS: OutsourcingGanttStageKey[] = [
  'issue',
  'weaving',
  'dyeing',
  'finishing',
  'inspection',
  'warehouse',
];

export interface OutsourcingGanttRow {
  key: string;
  orderNo: string;
  productName: string;
  stage: OutsourcingGanttStageKey;
  stageLabel: string;
  plannedStart: string;
  plannedEnd: string;
  actualStart: string;
  actualEnd: string;
  processor: string;
  status: string;
  statusLabel: string;
  statusType: string;
  statusColorKey: string;
  delayDays: number | null;
  completionPercent: number | null;
  source: string;
  /** 时间轴上的起止（用于甘特条定位），ISO 日期字符串，可能为空 */
  barStart: string;
  barEnd: string;
}

export interface OutsourcingGanttSummary {
  orderCount: number;
  stageCount: number;
  delayCount: number;
}

export interface OutsourcingGanttTimeline {
  start: string;
  end: string;
}

/** 委外加工类型 → 六工序映射（其余类型不落入外发进度甘特，避免内部生产概念） */
const OUTSOURCING_TYPE_TO_STAGE: Record<string, OutsourcingGanttStageKey> = {
  weaving: 'weaving',
  dyeing: 'dyeing',
  finishing: 'finishing',
};

const DAY_MS = 24 * 60 * 60 * 1000;

/** 日期字符串（YYYY-MM-DD 或 ISO）转 UTC 毫秒；空/非法值返回 null */
export function toDateMillis(date: string | null | undefined): number | null {
  if (!date) return null;
  const value = /^\d{4}-\d{2}-\d{2}$/.test(date) ? date : String(date).slice(0, 10);
  const parsed = new Date(`${value}T00:00:00Z`).getTime();
  return Number.isFinite(parsed) ? parsed : null;
}

/** 两个日期（天）间隔，缺任一返回 null */
export function daysBetween(
  from: string | null | undefined,
  to: string | null | undefined
): number | null {
  const fromMs = toDateMillis(from);
  const toMs = toDateMillis(to);
  if (fromMs == null || toMs == null) return null;
  return Math.round((toMs - fromMs) / DAY_MS);
}

/** 数值字符串（Decimal 序列化）归一化，缺/非法返回 null */
export function toNum(value: string | null | undefined): number | null {
  if (value == null || value === '') return null;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : null;
}

/** 延期天数：计划结束日 - 实际结束日，仅两者均存在且实际晚于计划时取正值 */
export function delayDays(
  plannedEnd: string | null | undefined,
  actualEnd: string | null | undefined
): number | null {
  const diff = daysBetween(plannedEnd, actualEnd);
  if (diff == null || diff <= 0) return null;
  return diff;
}

/** 完成百分比：优先用真实回发数量 / 发出数量；均缺失时取整 0（不虚构中间值） */
export function completionPercent(
  issueQuantity: string | null | undefined,
  returnQuantity: string | null | undefined
): number | null {
  const issued = toNum(issueQuantity);
  const returned = toNum(returnQuantity);
  if (issued == null || issued <= 0) return null;
  if (returned == null) return 0;
  const percent = Math.round((returned / issued) * 100);
  return Math.max(0, Math.min(100, percent));
}

/**
 * 委外加工单状态 → 17 态外发工序状态（按工序分组派生，缺字段/未知类型显示空）
 * 加工中/已收回/已结算/已关闭 → 对应完成态；草稿 → 待处理；取消 → 已取消。
 */
export function stageStatusFromOutsourcingStatus(
  stage: OutsourcingGanttStageKey,
  outsourcingStatus: string
): string {
  const inProgressStatus: Record<OutsourcingGanttStageKey, string> = {
    issue: 'ISSUED',
    weaving: 'WEAVING',
    dyeing: 'DYEING',
    finishing: 'SETTING',
    inspection: 'INSPECTING',
    warehouse: 'WAREHOUSED',
  };
  const completedStatus: Record<OutsourcingGanttStageKey, string> = {
    issue: 'ISSUED',
    weaving: 'WEAVING',
    dyeing: 'DYEING_DONE',
    finishing: 'SETTING_DONE',
    inspection: 'INSPECTION_DONE',
    warehouse: 'WAREHOUSED',
  };
  const pendingStatus: Record<OutsourcingGanttStageKey, string> = {
    issue: 'PENDING_ISSUE',
    weaving: 'PENDING_DYEING',
    dyeing: 'PENDING_DYEING',
    finishing: 'PENDING_SETTING',
    inspection: 'PENDING_INSPECTION',
    warehouse: 'PENDING_WAREHOUSE',
  };
  if (outsourcingStatus === 'draft') return pendingStatus[stage];
  if (outsourcingStatus === 'cancelled') return 'CANCELLED';
  if (outsourcingStatus === 'processing') return inProgressStatus[stage];
  if (
    outsourcingStatus === 'received' ||
    outsourcingStatus === 'settled' ||
    outsourcingStatus === 'closed'
  )
    return completedStatus[stage];
  return '';
}

export interface BuildOutsourcingGanttOptions {
  orders: ProductionOrder[];
  outsourcingOrders: OutsourcingOrder[];
  supplierLabels: Map<number, string>;
}

/**
 * 按订单 × 六工序展开外发进度行；缺字段一律 '-'，来源列标注映射依据。
 * 纯函数，便于本地静态推导与后续单测（不发起网络请求）。
 */
export function buildOutsourcingGanttRows(
  options: BuildOutsourcingGanttOptions,
  t: (key: string) => string
): OutsourcingGanttRow[] {
  const { orders, outsourcingOrders, supplierLabels } = options;
  const rows: OutsourcingGanttRow[] = [];

  const linked = new Map<number, OutsourcingOrder[]>();
  for (const order of outsourcingOrders) {
    if (order.production_order_id == null) continue;
    const existing = linked.get(order.production_order_id) ?? [];
    existing.push(order);
    linked.set(order.production_order_id, existing);
  }

  const supplierLabel = (id: number | null | undefined): string => {
    if (id == null) return '-';
    return supplierLabels.get(id) ?? `#${id}`;
  };

  const stageLabelOf = (stage: OutsourcingGanttStageKey): string =>
    t(`outsourcing.gantt.stages.${stage}`);

  const sourceColumnLabel = t('outsourcing.gantt.columnSource');

  interface OrderGroup {
    key: string;
    orderNo: string;
    productName: string;
    mainOrder: ProductionOrder | null;
    groupOutsourcing: OutsourcingOrder[];
  }

  const orderGroups: OrderGroup[] = [];

  // 生产订单 × 关联委外加工单
  for (const order of orders) {
    orderGroups.push({
      key: `prod-${order.id}`,
      orderNo: order.order_no,
      productName: order.product_name ?? '-',
      mainOrder: order,
      groupOutsourcing: linked.get(order.id) ?? [],
    });
  }

  // 无关联生产订单（或生产订单不在当前列表）的委外加工单仍纳入，避免丢数据
  const groupedIds = new Set(orders.map(o => o.id).filter(id => id != null));
  const orphanGroups = new Map<number, OutsourcingOrder[]>();
  for (const o of outsourcingOrders) {
    if (o.production_order_id == null || groupedIds.has(o.production_order_id)) continue;
    const arr = orphanGroups.get(o.production_order_id) ?? [];
    arr.push(o);
    orphanGroups.set(o.production_order_id, arr);
  }
  for (const [oid, arr] of orphanGroups.entries()) {
    orderGroups.push({
      key: `outs-${oid}`,
      orderNo: arr[0]?.order_no ?? String(oid),
      productName: '-',
      mainOrder: null,
      groupOutsourcing: arr,
    });
  }

  for (const group of orderGroups) {
    const groupOrders = group.groupOutsourcing;

    for (const stage of OUTSOURCING_GANTT_STAGE_KEYS) {
      let plannedStart = '';
      let plannedEnd = '';
      let actualStart = '';
      let actualEnd = '';
      let processor = '-';
      let status = '';
      let delay = null as number | null;
      let completion = null as number | null;
      let source = '-';

      if (stage === 'issue') {
        // 发坯：取关联委外单中最早发料日，作为该工序的时间参考
        const earliest = groupOrders
          .filter(o => o.issue_date)
          .sort((a, b) => (a.issue_date < b.issue_date ? -1 : 1))[0];
        if (earliest) {
          plannedStart = earliest.issue_date;
          actualStart = earliest.issue_date;
          processor = supplierLabel(earliest.supplier_id);
          status = stageStatusFromOutsourcingStatus('issue', earliest.status);
          completion = completionPercent(earliest.issue_quantity, earliest.return_quantity);
          source = `${sourceColumnLabel}: ${earliest.order_no}`;
        }
      } else if (stage === 'weaving' || stage === 'dyeing' || stage === 'finishing') {
        // 织造/染色/定型：按委外加工类型取对应工序
        const stageOrder = groupOrders.find(o => OUTSOURCING_TYPE_TO_STAGE[o.order_type] === stage);
        if (stageOrder) {
          plannedStart = stageOrder.issue_date;
          plannedEnd = stageOrder.expected_return_date ?? '';
          actualStart = stageOrder.issue_date;
          actualEnd = stageOrder.actual_return_date ?? '';
          processor = supplierLabel(stageOrder.supplier_id);
          status = stageStatusFromOutsourcingStatus(stage, stageOrder.status);
          completion = completionPercent(stageOrder.issue_quantity, stageOrder.return_quantity);
          delay = delayDays(stageOrder.expected_return_date, stageOrder.actual_return_date);
          source = `${sourceColumnLabel}: ${stageOrder.order_no}`;
        }
      } else if (stage === 'inspection') {
        // 验布：取关联委外单中已收回（received/settled/closed）且实际回仓日期最晚的一张
        const inspected = groupOrders
          .filter(o => ['received', 'settled', 'closed'].includes(o.status) && o.actual_return_date)
          .sort((a, b) => (a.actual_return_date! < b.actual_return_date! ? 1 : -1))[0];
        if (inspected) {
          plannedStart = inspected.issue_date;
          plannedEnd = inspected.expected_return_date ?? '';
          actualStart = inspected.issue_date;
          actualEnd = inspected.actual_return_date ?? '';
          processor = supplierLabel(inspected.supplier_id);
          status = stageStatusFromOutsourcingStatus('inspection', inspected.status);
          completion = completionPercent(inspected.issue_quantity, inspected.return_quantity);
          delay = delayDays(inspected.expected_return_date, inspected.actual_return_date);
          source = `${sourceColumnLabel}: ${inspected.order_no}`;
        }
      } else {
        // 入库：取关联委外单中已结算/已关闭（settled/closed）且实际回仓日期最晚的一张；
        // 无委外单但生产订单已有实际完工日时，以生产订单实际/计划起止作为参考，
        // 来源列明确标注，不虚构委外单字段
        const warehoused = groupOrders
          .filter(o => ['settled', 'closed'].includes(o.status) && o.actual_return_date)
          .sort((a, b) => (a.actual_return_date! < b.actual_return_date! ? 1 : -1))[0];
        if (warehoused) {
          plannedStart = warehoused.issue_date;
          plannedEnd = warehoused.expected_return_date ?? '';
          actualStart = warehoused.issue_date;
          actualEnd = warehoused.actual_return_date ?? '';
          processor = supplierLabel(warehoused.supplier_id);
          status = stageStatusFromOutsourcingStatus('warehouse', warehoused.status);
          completion = completionPercent(warehoused.issue_quantity, warehoused.return_quantity);
          delay = delayDays(warehoused.expected_return_date, warehoused.actual_return_date);
          source = `${sourceColumnLabel}: ${warehoused.order_no}`;
        } else if (group.mainOrder?.actual_end_date) {
          plannedStart = group.mainOrder.planned_start_date ?? '';
          plannedEnd = group.mainOrder.planned_end_date ?? '';
          actualStart = group.mainOrder.actual_start_date ?? '';
          actualEnd = group.mainOrder.actual_end_date;
          status = stageStatusFromOutsourcingStatus('warehouse', 'closed');
          source = `${sourceColumnLabel}: ${group.mainOrder.order_no}`;
        }
      }

      const statusLabel = status ? getStageStatusLabel(status) : '-';
      const statusType = status ? getStageStatusType(status) : 'info';
      const statusColorKey = status ? getStageStatusColorKey(status) : 'neutral';
      const barStartRaw = plannedStart || actualStart;
      const barEndRaw = plannedEnd || actualEnd;
      const barStart = toDateMillis(barStartRaw) != null ? barStartRaw : '';
      const barEnd = toDateMillis(barEndRaw) != null ? barEndRaw : '';

      rows.push({
        key: `${group.key}-${stage}`,
        orderNo: group.orderNo,
        productName: group.productName,
        stage,
        stageLabel: stageLabelOf(stage),
        plannedStart: plannedStart || '-',
        plannedEnd: plannedEnd || '-',
        actualStart: actualStart || '-',
        actualEnd: actualEnd || '-',
        processor,
        status,
        statusLabel,
        statusType,
        statusColorKey,
        delayDays: delay,
        completionPercent: completion,
        source,
        barStart,
        barEnd,
      });
    }
  }

  return rows;
}

/** 全量时间轴：取所有有日期的行求 min/max；缺全部日期时回退到「今日 ±14 天」 */
export function buildOutsourcingGanttTimeline(
  rows: OutsourcingGanttRow[]
): OutsourcingGanttTimeline {
  const dates = rows
    .flatMap(r => [r.barStart, r.barEnd])
    .filter(Boolean)
    .map(d => toDateMillis(d))
    .filter((n): n is number => n != null && Number.isFinite(n));
  if (dates.length === 0) {
    const now = new Date();
    const start = new Date(now.getTime() - 14 * DAY_MS);
    const end = new Date(now.getTime() + 14 * DAY_MS);
    return {
      start: start.toISOString().slice(0, 10),
      end: end.toISOString().slice(0, 10),
    };
  }
  return {
    start: new Date(Math.min(...dates)).toISOString().slice(0, 10),
    end: new Date(Math.max(...dates)).toISOString().slice(0, 10),
  };
}

export function useOutsourcingGantt() {
  const { t } = useI18n({ useScope: 'global' });

  const loading = ref(false);
  const orders = ref<ProductionOrder[]>([]);
  const outsourcingOrders = ref<OutsourcingOrder[]>([]);
  const supplierLabels = ref<Map<number, string>>(new Map());

  const rows = computed(() =>
    buildOutsourcingGanttRows(
      {
        orders: orders.value,
        outsourcingOrders: outsourcingOrders.value,
        supplierLabels: supplierLabels.value,
      },
      t
    )
  );

  const timeline = computed(() => buildOutsourcingGanttTimeline(rows.value));

  const summary = computed<OutsourcingGanttSummary>(() => ({
    orderCount: new Set(rows.value.map(r => r.orderNo)).size,
    stageCount: rows.value.length,
    delayCount: rows.value.filter(r => r.delayDays != null).length,
  }));

  async function fetch() {
    loading.value = true;
    try {
      const [prodRes, outRes, supRes] = await Promise.all([
        getProductionOrderList({ page: 1, page_size: 500 }),
        getOutsourcingOrderList({ page: 1, page_size: 500 }),
        getSupplierList({ page: 1, page_size: 500 }),
      ]);
      orders.value = prodRes.data?.items ?? [];
      outsourcingOrders.value = outRes.data?.items ?? [];
      const map = new Map<number, string>();
      for (const s of supRes.data?.items ?? []) {
        const label = s.supplier_code
          ? `${s.supplier_name}（${s.supplier_code}）`
          : s.supplier_name;
        map.set(s.id, label);
      }
      supplierLabels.value = map;
    } catch (e: unknown) {
      orders.value = [];
      outsourcingOrders.value = [];
      supplierLabels.value = new Map();
      if (!isGlobalErrorShown(e)) {
        ElMessage.error((e as Error).message || t('outsourcing.gantt.loadFailed'));
      }
    } finally {
      loading.value = false;
    }
  }

  return {
    loading,
    rows,
    timeline,
    summary,
    supplierLabels,
    fetch,
  };
}
