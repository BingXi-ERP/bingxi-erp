/**
 * useCreate - 采购单创建表单 composable
 * 任务编号: P13 批 1 B3 I-1（拆分 purchase/index.vue 新建采购单对话框）
 */
import { ref } from 'vue';
import { ElMessage, type FormInstance, type FormRules } from 'element-plus';
import { msg } from '@/utils/message';
import { isGlobalErrorShown } from '@/api/request';
import { createPurchaseOrder } from '@/api/purchase';
import { resolveSkuMapping } from '@/api/sku-mapping';
import { i18n } from '@/i18n';
import type { Product } from '@/api/product';

/** SKU 对照解析结果（只读展示用） */
export interface ResolvedMapping {
  supplier_product_code: string;
  supplier_color_no: string;
  supplier_price: string | null;
}

/**
 * 采购明细行数据结构
 */
export interface CreateItem {
  product_id: number | undefined;
  color_id: number | null;
  /**
   * 所选色号选项的色号编号（color_no）：提交时透传后端明细 `color_no`，
   * 落库为采购明细色号快照列 color_code。未选色号时为 null，提交省略该键。
   */
  color_no?: string | null;
  quantity: number;
  /**
   * 行级单价，undefined 或 null 表示未填写，0 是人工显式声明的合法值（样布 赠品 寄售行）；
   * 提交前由 items 必填规则拦截未填写行，落库列 purchase_order_item.unit_price（NOT NULL）。
   * 初值留空而不是 0：把未填预置成 0 会让"漏录单价"与"声明 0 价"在进项与成本台账里不可区分。
   */
  unit_price: number | undefined;
  /**
   * 行级税率（百分数口径，13 表示 13%），undefined/null=未填写，0=显式"无进项票"为合法提交值，
   * 提交前由 items 必填规则拦截未填写行，落库列 purchase_order_item.tax_percent（NOT NULL）。
   */
  tax_rate: number | undefined;
  subtotal: number;
  /** 交货容差百分比（undefined=未填，提交时转为 null） */
  quantity_tolerance_pct: number | undefined;
  /** resolveSkuMapping 成功后的只读信息 */
  resolved: ResolvedMapping | null;
  /**
   * resolveSkuMapping 被拒时这一行的可执行原因。优先取后端出参里可外显的 message
   * （该端点的拒绝文案会分开口径说清压根没建对照，还是只有不分色号的通用对照而缺本色号的色号级对照），
   * 后端只回脱敏常量时退回本地文案。解析成功或尚未尝试时为 null。
   * 挂在行上而不是只弹一次提示，因为补对照要离开本对话框去SKU对照表，
   * 提示消失后"供应商标识"这一列还得说清自己是为什么空着。
   */
  resolve_error: string | null;
  /**
   * 行级解析状态机：idle=未真正发起解析（前置三要素不齐或刚被清空）、resolving=请求在途、
   * done=请求已收口（成功看 resolved，被拒看 resolve_error）。
   * 区分"正在校验"与"从未发起"：resolved/resolve_error 双空在 idle 态同样成立，
   * 不能据此渲染校验中，需按 resolve_state 判定。
   */
  resolve_state: 'idle' | 'resolving' | 'done';
}

/**
 * 新建采购单表单数据结构
 */
export interface CreateFormData {
  supplier_id: number | undefined;
  order_date: string;
  required_date: string;
  remark: string;
  /** 收货仓库（后端 validate_order_request 强制非空且真实存在） */
  warehouse_id: number | undefined;
  /** 归属部门（后端 validate_order_request 强制非空且真实存在） */
  department_id: number | undefined;
  items: CreateItem[];
}

/**
 * 新建采购单表单初始默认值
 */
const defaultItem = (): CreateItem => ({
  product_id: undefined,
  color_id: null,
  quantity: 1,
  // 单价不预填 0，新建时留空由人工填写（0 只能由人工显式敲出）
  unit_price: undefined,
  // 税率不预填任何档位，新建时留空由人工填写（无默认 13 之类硬编）
  tax_rate: undefined,
  subtotal: 0,
  quantity_tolerance_pct: undefined,
  resolved: null,
  resolve_error: null,
  resolve_state: 'idle',
});

const defaultForm = (): CreateFormData => ({
  supplier_id: undefined,
  order_date: new Date().toISOString().split('T')[0],
  required_date: '',
  remark: '',
  warehouse_id: undefined,
  department_id: undefined,
  items: [defaultItem()],
});

/**
 * 取一行SKU对照解析失败后可显示的拒绝原因。
 * resolve 端点会把"没建对照"和"只有不分色号的通用对照、缺本色号的色号级对照"两种情形
 * 分成两条可外显文案，优先原样用出参 message（拦截器弹出的也是它，两处必须同源），
 * 出参没有可读文案时才退回本地兜底，避免这一列显示一个空字符串冒充原因。
 */
function resolveFailureReason(error: unknown): string {
  const serverMessage = (error as { response?: { data?: { message?: string } } })?.response?.data
    ?.message;
  return serverMessage && serverMessage.trim() !== ''
    ? serverMessage
    : i18n.global.t('message.skuMappingResolveFailed');
}

/**
 * 对话框把本地表单回写父层前，把解析三件套（resolved/resolve_error/resolve_state）
 * 从父层现值带回来。
 *
 * 对话框的 localForm 是深克隆：解析请求在途时克隆里仍是发请求前的旧值，
 * 用户在途期间的任意编辑都会触发整体回写，若不保留这三件，刚写入父层的
 * resolving/resolved 会被打回 idle——供应商标识列就此永远停在「SKU对照尚未解析」。
 * 解析三件套的唯一权威在父层（handleColorSelect），对话框只读不写。
 */
export function withLiveResolveFields(
  payload: CreateFormData,
  live: CreateFormData
): CreateFormData {
  payload.items.forEach((it, i) => {
    const src = live.items[i];
    if (src) {
      it.resolved = src.resolved;
      it.resolve_error = src.resolve_error;
      it.resolve_state = src.resolve_state;
    }
  });
  return payload;
}

/**
 * 采购单创建表单 composable
 */
export function useCreate(products: () => Product[], onSuccess: () => void) {
  const createDialogVisible = ref(false);
  const createFormRef = ref<FormInstance>();
  // 建单在途：提交前要先异步校验表单，若等校验返回才置位，连点两下会各建一张采购单
  const creating = ref(false);
  const createFormRules: FormRules = {
    supplier_id: [{ required: true, message: '请选择供应商', trigger: 'change' }],
    order_date: [{ required: true, message: '请选择订单日期', trigger: 'change' }],
    warehouse_id: [
      {
        required: true,
        message: i18n.global.t('purchase.createDlg.warehouseRequired'),
        trigger: 'change',
      },
    ],
    department_id: [
      {
        required: true,
        message: i18n.global.t('purchase.createDlg.departmentRequired'),
        trigger: 'change',
      },
    ],
    items: [
      {
        // 行级单价与税率就地必填校验（不靠后端 400 兜回），口径与 submitCreate 的 validItems 一致，
        // 仅对已选产品且有数量的行要求；0 是合法值，只有 undefined/null 才算未填。
        // 先点名单价再点名税率：漏录单价是本表最容易被当成"已填 0"的一列，提示要指名。
        validator: (_rule: unknown, value: CreateItem[], cb: (error?: Error) => void) => {
          const filled = value.filter(i => i.product_id && i.quantity > 0);
          const missingUnitPrice = filled.find(i => i.unit_price == null);
          if (missingUnitPrice) {
            cb(new Error(i18n.global.t('purchase.createDlg.unitPriceRequired')));
            return;
          }
          const missingTaxRate = filled.find(i => i.tax_rate == null);
          if (missingTaxRate) {
            cb(new Error(i18n.global.t('purchase.createDlg.taxRateRequired')));
            return;
          }
          cb();
        },
        trigger: 'change',
      },
    ],
  };
  const createForm = ref<CreateFormData>(defaultForm());
  /**
   * 行号 → 解析请求序号。对话框在途编辑会整体替换父层表单对象，
   * 旧响应落地前必须核对序号与三要素，过期响应直接丢弃。
   */
  const resolveSeqByIndex = new Map<number, number>();

  /**
   * 打开创建采购单对话框
   */
  const handleCreate = () => {
    createForm.value = defaultForm();
    createDialogVisible.value = true;
  };

  /**
   * 添加采购明细行
   */
  const addItem = () => {
    createForm.value.items.push(defaultItem());
  };

  /**
   * 移除采购明细行
   */
  const removeItem = (index: number) => {
    if (createForm.value.items.length > 1) {
      createForm.value.items.splice(index, 1);
    }
  };

  /**
   * 选择产品时带出物料参考价填入单价，清空色号相关
   * 物料无参考价就留空（交 items 必填校验拦），不补 0：补 0 等于替用户声明这是一张 0 价行
   */
  const handleProductSelect = (index: number) => {
    const product = products().find(p => p.id === createForm.value.items[index].product_id);
    if (product) {
      // 出参 price 是 DECIMAL 字符串（NULL→null）：有值才 Number 归一，缺值留空交 items 必填校验拦
      const rawPrice = product.price;
      createForm.value.items[index].unit_price =
        rawPrice == null || rawPrice === '' ? undefined : Number(rawPrice);
      calculateSubtotal(createForm.value.items[index]);
    }
    // 换产品时清色号、色号编号和已解析映射，也清掉上一行遗留的拒绝原因与解析状态；
    // 同时作废在途解析，旧产品的响应不得落到换过产品的行上
    resolveSeqByIndex.set(index, (resolveSeqByIndex.get(index) ?? 0) + 1);
    createForm.value.items[index].color_id = null;
    createForm.value.items[index].color_no = null;
    createForm.value.items[index].resolved = null;
    createForm.value.items[index].resolve_error = null;
    createForm.value.items[index].resolve_state = 'idle';
  };

  /**
   * 选择色号后触发 resolveSkuMapping（需 supplier_id 与 product_id 与 color_id 均已填）
   * 解析被拒时把后端点名的原因挂到该行，由"供应商标识"列就地显示并在提交前点名行号，
   * 这里不再另弹一条固定文案（拦截器弹的就是后端原因，再叠一条泛化文案只会与它互相矛盾）
   */
  const handleColorSelect = async (
    index: number,
    overrides?: {
      supplier_id?: number | null;
      product_id?: number | null;
      color_id?: number | null;
      color_no?: string | null;
    }
  ) => {
    const item = createForm.value.items[index];
    // dialog 本地表单经 nextTick 异步回写父态，色号 change 当帧父态仍是旧值；
    // 调用方显式传入当前值即以此为准，避免解析请求因读到旧 color_id 而从不发出
    const supplierId = overrides ? (overrides.supplier_id ?? null) : createForm.value.supplier_id;
    if (overrides) {
      if (overrides.product_id != null) item.product_id = overrides.product_id;
      if (overrides.color_id != null) item.color_id = overrides.color_id;
      else if (overrides.color_id === null) item.color_id = null;
      // 色号编号随色号选择一并带出（未选色号传 null 即清空），供提交时透传 color_no
      if (overrides.color_no !== undefined) item.color_no = overrides.color_no;
    }
    if (!supplierId || !item.product_id || !item.color_id) {
      // 三要素不齐即作废在途解析，旧响应不得冒充当前行
      resolveSeqByIndex.set(index, (resolveSeqByIndex.get(index) ?? 0) + 1);
      item.resolved = null;
      item.resolve_error = null;
      item.resolve_state = 'idle';
      return;
    }
    // 发请求前先清空上一轮的解析结果。换供应商时在途窗口里那一列若仍挂着上一个供应商的对照，
    // 提交门认的就是这个 resolved，等于把别的供应商标识当成当前行的事实
    item.resolved = null;
    item.resolve_error = null;
    item.resolve_state = 'resolving';
    const reqProductId = item.product_id;
    const reqColorId = item.color_id;
    // 每行一个单调序号：换产品/色号/供应商都会重发解析并递增序号，旧响应落地时
    // 序号已过期，必须丢弃，否则会把上一个供应商/色号的对照挂到当前行。
    const seq = (resolveSeqByIndex.get(index) ?? 0) + 1;
    resolveSeqByIndex.set(index, seq);
    // 回写窗口：解析在途时对话框的任意编辑都会经 update:form 整体替换父层表单，
    // 发请求前捕获的 item 就此脱离当前表单；落点必须按行号重取并核对三要素，
    // 否则结果写进旧对象，界面上的行永远停在「SKU对照尚未解析」。
    const liveItem = (): CreateItem | null => {
      if (resolveSeqByIndex.get(index) !== seq) return null;
      const live = createForm.value.items[index];
      if (!live) return null;
      if (live.product_id !== reqProductId || live.color_id !== reqColorId) return null;
      return live;
    };
    try {
      const res = await resolveSkuMapping({
        product_id: reqProductId,
        color_id: reqColorId,
        supplier_id: supplierId,
      });
      const target = liveItem();
      if (!target) return;
      const m = res.data;
      if (m) {
        target.resolved = {
          supplier_product_code: m.supplier_product_code,
          supplier_color_no: m.supplier_color_no ?? '',
          supplier_price: m.supplier_price,
        };
        // 默认单价取协议价，允许现谈覆盖；协议价取不到有限数值就保持留空，
        // 由 items 必填校验拦，不静默补 0（显式 0 只能由人工敲）
        if (m.supplier_price != null) {
          const mappedPrice = Number(m.supplier_price);
          if (Number.isFinite(mappedPrice)) {
            target.unit_price = mappedPrice;
            calculateSubtotal(target);
          }
        }
      } else {
        // 200 但 data 为空的异常出参不能停在"正在校验"那一态，按解析失败挂上兜底原因
        target.resolve_error = i18n.global.t('message.skuMappingResolveFailed');
      }
    } catch (error: unknown) {
      const target = liveItem();
      if (!target) return;
      target.resolve_error = resolveFailureReason(error);
      console.error('[purchase] resolveSkuMapping error:', error);
    }
    // 无论成功、200 空出参还是被拒，这一行都已收口：状态落到 done，
    // 界面据此判定"不再校验中"，避免请求已结束仍挂着"正在校验SKU对照"
    const settled = liveItem();
    if (settled) settled.resolve_state = 'done';
  };

  /**
   * 供应商变更时，若已选产品+色号则重新解析
   * supplierId 为对话框本地表单当前选中的供应商（可空）：dialog 的本地表单经 nextTick
   * 异步回写父态，change 当帧父态仍是旧供应商，用旧值解析会把上一个供应商的对照挂到本行。
   */
  const handleSupplierChange = (supplierId?: number | undefined) => {
    // 调用方（对话框 change 当帧）显式传当前值；传空即「清空供应商」，
    // 不得回退父层旧供应商——父层经 nextTick 才回写，回退会把旧供应商当成新值重解析。
    const currentSupplierId = supplierId ?? null;
    for (let i = 0; i < createForm.value.items.length; i++) {
      const item = createForm.value.items[i];
      if (item.product_id && item.color_id && currentSupplierId) {
        handleColorSelect(i, { supplier_id: currentSupplierId });
      } else {
        // 不重发的行同样作废在途解析：换/清供应商后，旧供应商的响应不得落地
        resolveSeqByIndex.set(i, (resolveSeqByIndex.get(i) ?? 0) + 1);
        item.resolved = null;
        item.resolve_error = null;
        item.resolve_state = 'idle';
      }
    }
  };

  /**
   * 重算小计金额
   */
  const calculateSubtotal = (item: CreateItem) => {
    item.subtotal = (item.quantity || 0) * (item.unit_price || 0);
  };

  /**
   * 计算总金额
   */
  const calculateTotal = () => {
    return createForm.value.items.reduce(
      (sum: number, item: CreateItem) => sum + (item.subtotal || 0),
      0
    );
  };

  /**
   * 提交新建采购单
   */
  const submitCreate = async () => {
    if (creating.value) return;
    creating.value = true;
    try {
      await createFormRef.value?.validate();
    } catch {
      creating.value = false;
      return;
    }
    const validItems = createForm.value.items.filter(item => item.product_id && item.quantity > 0);
    if (validItems.length === 0) {
      creating.value = false;
      msg.warning('pleaseAddPurchaseDetail');
      return;
    }
    // 普通新建采购不对「已选色号但 SKU 对照未解析成功」做前端硬拦截：
    // 后端普通新建（不带来源销售订单）本就不做 SKU 对照解析、允许无对照或无色号建单，
    // 对照解析只是"供应商标识"列的只读带出。解析被拒的原因已在行内就地展示，不阻断提交。
    // supplier_id/order_date/warehouse_id/department_id 均由表单必填校验保证非空，
    // 缺失时上方 validate() 已中断，此处收敛类型供契约负载使用。
    const supplierId = createForm.value.supplier_id;
    const orderDate = createForm.value.order_date;
    const warehouseId = createForm.value.warehouse_id;
    const departmentId = createForm.value.department_id;
    if (supplierId == null || !orderDate || warehouseId == null || departmentId == null) {
      // validate() 理论上已拦截；显式兜底返回而非把 undefined 发往后端
      creating.value = false;
      return;
    }
    try {
      await createPurchaseOrder({
        supplier_id: supplierId,
        order_date: orderDate,
        warehouse_id: warehouseId,
        department_id: departmentId,
        expected_delivery_date: createForm.value.required_date || undefined,
        notes: createForm.value.remark || undefined,
        items: validItems.map((item, idx) => ({
          line_no: idx + 1,
          material_id: item.product_id!,
          quantity_ordered: item.quantity,
          // unit_price 已由上方 items 必填校验保证为数值（0 为人工显式声明的合法值），
          // ! 仅收敛类型不设默认
          unit_price: item.unit_price!,
          // tax_rate 已由上方 items 必填校验保证为数值（0 为合法提交值），! 仅收敛类型不设默认
          tax_rate: item.tax_rate!,
          ...(item.quantity_tolerance_pct != null
            ? { quantity_tolerance_pct: item.quantity_tolerance_pct }
            : {}),
          // 色号编号透传后端明细 color_no（落 color_code 快照列）；未选色号省略该键，不传 null 冒充
          ...(item.color_no ? { color_no: item.color_no } : {}),
        })),
      });
      msg.success('purchaseOrderCreated');
      createDialogVisible.value = false;
      onSuccess();
    } catch (error: unknown) {
      // 响应拦截器对失败请求已外显统一提示（error 带 GLOBAL_ERROR_SHOWN 标记），
      // 不再重复弹 toast，避免同一次失败触发两个同文案提示。
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : '') || msg.translate('createFailed')
        );
      }
    } finally {
      creating.value = false;
    }
  };

  return {
    createDialogVisible,
    createFormRef,
    createFormRules,
    creating,
    createForm,
    handleCreate,
    addItem,
    removeItem,
    handleProductSelect,
    handleColorSelect,
    handleSupplierChange,
    calculateSubtotal,
    calculateTotal,
    submitCreate,
  };
}
