<template>
  <wd-tag :type="presentation.type">{{ t(presentation.labelKey) }}</wd-tag>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import type { TagType } from 'wot-design-uni/components/wd-tag/types'
import { t, type MessageKey } from '../i18n'
import {
  normalizeColorCardStatus,
  normalizeCustomerStatus,
  normalizeNotificationStatus,
  normalizeOaAnnouncementStatus,
  normalizePaymentStatus,
  normalizePrintTaskStatus,
  normalizeProductStatus,
  normalizeSalesDeliveryStatus,
  normalizeSalesOrderStatus,
  normalizeSalesReturnStatus,
  type ColorCardStatus,
  type CustomerStatus,
  type NotificationStatus,
  type OaAnnouncementStatus,
  type PaymentStatus,
  type PrintTaskStatus,
  type ProductStatus,
  type SalesDeliveryStatus,
  type SalesOrderStatus,
  type SalesReturnStatus,
} from '../trade'

type StatusDomain =
  | 'sales-order'
  | 'sales-return'
  | 'sales-delivery'
  | 'payment'
  | 'print-task'
  | 'customer'
  | 'product'
  | 'color-card'
  | 'notification'
  | 'oa-announcement'

interface StatusPresentation {
  labelKey: MessageKey
  type: TagType
}

const salesOrderPresentations: Record<SalesOrderStatus, StatusPresentation> = {
  draft: { labelKey: 'statusTag.salesOrderDraft', type: 'default' },
  pending: { labelKey: 'statusTag.salesOrderPending', type: 'warning' },
  approved: { labelKey: 'statusTag.salesOrderApproved', type: 'primary' },
  partial_shipped: { labelKey: 'statusTag.salesOrderPartialShipped', type: 'primary' },
  shipped: { labelKey: 'statusTag.salesOrderShipped', type: 'primary' },
  completed: { labelKey: 'statusTag.salesOrderCompleted', type: 'success' },
  cancelled: { labelKey: 'statusTag.salesOrderCancelled', type: 'default' },
  rejected: { labelKey: 'statusTag.salesOrderRejected', type: 'danger' },
}

const salesReturnPresentations: Record<SalesReturnStatus, StatusPresentation> = {
  DRAFT: { labelKey: 'statusTag.salesReturnDraft', type: 'default' },
  SUBMITTED: { labelKey: 'statusTag.salesReturnSubmitted', type: 'warning' },
  APPROVED: { labelKey: 'statusTag.salesReturnApproved', type: 'primary' },
  REJECTED: { labelKey: 'statusTag.salesReturnRejected', type: 'danger' },
  COMPLETED: { labelKey: 'statusTag.salesReturnCompleted', type: 'success' },
}

const salesDeliveryPresentations: Record<SalesDeliveryStatus, StatusPresentation> = {
  pending: { labelKey: 'statusTag.salesDeliveryPending', type: 'warning' },
  shipped: { labelKey: 'statusTag.salesDeliveryShipped', type: 'success' },
  cancelled: { labelKey: 'statusTag.salesDeliveryCancelled', type: 'default' },
}

const paymentPresentations: Record<PaymentStatus, StatusPresentation> = {
  pending: { labelKey: 'statusTag.paymentPending', type: 'warning' },
  confirmed: { labelKey: 'statusTag.paymentConfirmed', type: 'success' },
  cancelled: { labelKey: 'statusTag.paymentCancelled', type: 'default' },
}

const printTaskPresentations: Record<PrintTaskStatus, StatusPresentation> = {
  pending: { labelKey: 'statusTag.printTaskPending', type: 'warning' },
  queued: { labelKey: 'statusTag.printTaskQueued', type: 'warning' },
  dispatched: { labelKey: 'statusTag.printTaskDispatched', type: 'primary' },
  succeeded: { labelKey: 'statusTag.printTaskSucceeded', type: 'success' },
  failed: { labelKey: 'statusTag.printTaskFailed', type: 'danger' },
}

const customerPresentations: Record<CustomerStatus, StatusPresentation> = {
  active: { labelKey: 'statusTag.customerActive', type: 'success' },
  inactive: { labelKey: 'statusTag.customerInactive', type: 'default' },
  merged: { labelKey: 'statusTag.customerMerged', type: 'primary' },
  blacklist: { labelKey: 'statusTag.customerBlacklist', type: 'danger' },
}

const productPresentations: Record<ProductStatus, StatusPresentation> = {
  active: { labelKey: 'statusTag.productActive', type: 'success' },
  inactive: { labelKey: 'statusTag.productInactive', type: 'default' },
}

const colorCardPresentations: Record<ColorCardStatus, StatusPresentation> = {
  draft: { labelKey: 'statusTag.colorCardDraft', type: 'default' },
  issued: { labelKey: 'statusTag.colorCardIssued', type: 'primary' },
  received: { labelKey: 'statusTag.colorCardReceived', type: 'primary' },
  used: { labelKey: 'statusTag.colorCardUsed', type: 'success' },
  expired: { labelKey: 'statusTag.colorCardExpired', type: 'warning' },
  archived: { labelKey: 'statusTag.colorCardArchived', type: 'default' },
  lost: { labelKey: 'statusTag.colorCardLost', type: 'danger' },
}

const notificationPresentations: Record<NotificationStatus, StatusPresentation> = {
  UNREAD: { labelKey: 'statusTag.notificationUnread', type: 'warning' },
  READ: { labelKey: 'statusTag.notificationRead', type: 'default' },
  PROCESSED: { labelKey: 'statusTag.notificationProcessed', type: 'success' },
  DELETED: { labelKey: 'statusTag.notificationDeleted', type: 'danger' },
}

const oaAnnouncementPresentations: Record<OaAnnouncementStatus, StatusPresentation> = {
  DRAFT: { labelKey: 'statusTag.announcementDraft', type: 'default' },
  PUBLISHED: { labelKey: 'statusTag.announcementPublished', type: 'success' },
  ARCHIVED: { labelKey: 'statusTag.announcementArchived', type: 'primary' },
}

const props = defineProps<{
  domain: StatusDomain
  value: string
}>()

const presentation = computed<StatusPresentation>(() => {
  if (props.domain === 'sales-order') {
    return salesOrderPresentations[normalizeSalesOrderStatus(props.value)]
  }
  if (props.domain === 'sales-return') {
    return salesReturnPresentations[normalizeSalesReturnStatus(props.value)]
  }
  if (props.domain === 'sales-delivery') {
    return salesDeliveryPresentations[normalizeSalesDeliveryStatus(props.value)]
  }
  if (props.domain === 'payment') {
    return paymentPresentations[normalizePaymentStatus(props.value)]
  }
  if (props.domain === 'print-task') {
    return printTaskPresentations[normalizePrintTaskStatus(props.value)]
  }
  if (props.domain === 'customer') {
    return customerPresentations[normalizeCustomerStatus(props.value)]
  }
  if (props.domain === 'product') {
    return productPresentations[normalizeProductStatus(props.value)]
  }
  if (props.domain === 'notification') {
    return notificationPresentations[normalizeNotificationStatus(props.value)]
  }
  if (props.domain === 'oa-announcement') {
    return oaAnnouncementPresentations[normalizeOaAnnouncementStatus(props.value)]
  }
  return colorCardPresentations[normalizeColorCardStatus(props.value)]
})
</script>
