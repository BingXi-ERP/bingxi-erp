export { default as SearchPage } from './pages/index/index.vue'
export { default as SearchResultPage } from './pages/result/index.vue'
export { default as SearchImagePage } from './pages/image/index.vue'
export { default as SearchRecordsPage } from './pages/records/index.vue'
export { searchService } from './services/search'
export { useSearch } from './composables/useSearch'
export {
  SEARCH_READ_PERMISSIONS,
  searchTypeSchema,
  searchQuerySchema,
  searchRouteSchema,
  searchDocTypeSchema,
} from './types'
export type {
  SearchType,
  SearchQuery,
  SearchResult,
  SearchDocType,
  ProductSearchHit,
  CustomerSearchHit,
  SalesOrderSearchHit,
} from './types'
