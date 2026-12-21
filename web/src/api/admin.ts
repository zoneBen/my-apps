import { apiRequest, type ApiMeta, type ApiResult } from './http'

export interface Category {
  id: string
  slug: string
  name: string
  parent_id: string | null
  sort_order: number
}

export interface CategoryRef {
  id: string
  slug: string
  name: string
}

export interface AdminMedia {
  id: string
  kind: 'image' | 'video'
  file_id: string
  poster_file_id: string | null
  alt_text: string
  sort_order: number
  url: string
  poster_url: string | null
}

export interface AdminProductListItem {
  id: string
  slug: string
  name: string
  summary: string
  type: string
  status: string
  category_id: string | null
  featured: boolean
  featured_rank: number
  hidden: boolean
  cover_file_id: string | null
  cover_url: string | null
  app_key: string
  like_count: number
  view_count: number
  download_count: number
  published_at: number | null
  created_at: number
  updated_at: number
}

export interface RelatedProductRef {
  id: string
  slug: string
  name: string
  type: string
  status: string
}

export interface AdminProduct {
  id: string
  slug: string
  name: string
  summary: string
  description_md: string
  type: string
  status: string
  category_id: string | null
  category: CategoryRef | null
  cover_file_id: string | null
  cover_url: string | null
  video_file_id: string | null
  video_url: string | null
  video_poster_file_id: string | null
  video_poster_url: string | null
  featured: boolean
  featured_rank: number
  hidden: boolean
  app_key: string
  require_client_signature: boolean
  signing_public_key: string | null
  like_count: number
  view_count: number
  download_count: number
  hot_score: number
  published_at: number | null
  created_at: number
  updated_at: number
  tags: string[]
  media: AdminMedia[]
  related_products: RelatedProductRef[]
}

export interface MediaInput {
  kind: 'image' | 'video'
  file_id: string
  poster_file_id?: string | null
  alt_text?: string
  sort_order?: number
}

export interface ProductPayload {
  name: string
  type: string
  summary: string
  description_md: string
  category_id: string | null
  tags: string[]
  featured: boolean
  featured_rank: number
  hidden: boolean
  cover_file_id: string | null
  video_file_id?: string | null
  video_poster_file_id?: string | null
  media?: MediaInput[]
  related_product_ids: string[]
}

export interface CreateProductPayload extends ProductPayload {
  slug: string
}

export interface ListResult<T> {
  items: T[]
  meta: ApiMeta
}

export interface Channel {
  id: string
  product_id: string
  slug: string
  name: string
  description: string
  is_default: boolean
  sort_order: number
  created_at: number
  updated_at: number
}

export interface Artifact {
  id: string
  file_id: string | null
  external_url: string | null
  is_external: boolean
  name: string
  kind: string
  size_bytes: number
  sha256: string
  signature: string | null
  sort_order: number
  download_count: number
  file_url: string
  created_at: number
  updated_at: number
}

export interface Release {
  id: string
  product_id: string
  channel_id: string
  version: string
  platform: string
  arch: string
  title: string
  notes_md: string
  status: string
  mandatory: boolean
  min_supported_version: string | null
  rollout_percent: number
  published_at: number | null
  created_at: number
  updated_at: number
  artifacts: Artifact[]
}

export interface ReleasePayload {
  channel_id: string
  version: string
  platform: string
  arch: string
  title: string
  notes_md: string
  mandatory: boolean
  min_supported_version: string | null
  rollout_percent: number
  artifacts?: Array<{
    file_id: string
    name: string
    kind: string
    signature?: string | null
    sort_order?: number
  }>
}

export interface UploadInitResponse {
  upload_id: string
  chunk_size: number
  total_chunks: number
  uploaded_chunks: number[]
  expires_at: number
}

export interface UploadStatus {
  upload_id: string
  status: string
  chunk_size: number
  total_chunks: number
  uploaded_chunks: number[]
  expires_at: number
  file_id: string | null
}

export interface FileDto {
  id: string
  original_name: string
  content_type: string
  size_bytes: number
  sha256: string
  visibility: string
  url: string
  created_at: number
  updated_at: number
}

export interface AuditItem {
  id: string
  actor_type: string
  actor_id: string | null
  action: string
  resource_type: string
  resource_id: string | null
  summary: string
  detail: unknown
  created_at: number
}

export interface SettingsData {
  values: Record<string, unknown>
}

function buildQuery(params: Record<string, string | number | boolean | undefined | null>): string {
  const search = new URLSearchParams()
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== null && value !== '') {
      search.set(key, String(value))
    }
  }
  const query = search.toString()
  return query ? `?${query}` : ''
}

export async function listCategories(): Promise<Category[]> {
  const { data } = await apiRequest<{ items: Category[] }>('/api/v1/admin/categories')
  return data.items
}

export async function createCategory(payload: {
  slug: string
  name: string
  sort_order?: number
  parent_id?: string | null
}): Promise<Category> {
  const { data } = await apiRequest<Category>('/api/v1/admin/categories', {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function updateCategory(
  id: string,
  payload: { slug: string; name: string; sort_order?: number; parent_id?: string | null },
): Promise<Category> {
  const { data } = await apiRequest<Category>(`/api/v1/admin/categories/${id}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  })
  return data
}

export async function deleteCategory(id: string): Promise<void> {
  await apiRequest(`/api/v1/admin/categories/${id}`, { method: 'DELETE' })
}

export async function listProducts(params: {
  q?: string
  status?: string
  type?: string
  featured?: boolean
  page?: number
  page_size?: number
}): Promise<ListResult<AdminProductListItem>> {
  const result = await apiRequest<{ items: AdminProductListItem[] }>(
    `/api/v1/admin/products${buildQuery(params)}`,
  )
  return { items: result.data.items, meta: result.meta }
}

export async function createProduct(payload: CreateProductPayload): Promise<AdminProduct> {
  const { data } = await apiRequest<AdminProduct>('/api/v1/admin/products', {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function getProduct(id: string): Promise<AdminProduct> {
  const { data } = await apiRequest<AdminProduct>(`/api/v1/admin/products/${id}`)
  return data
}

export async function updateProduct(id: string, payload: ProductPayload): Promise<AdminProduct> {
  const { data } = await apiRequest<AdminProduct>(`/api/v1/admin/products/${id}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  })
  return data
}

export async function archiveProduct(id: string): Promise<void> {
  await apiRequest(`/api/v1/admin/products/${id}`, { method: 'DELETE' })
}

export async function publishProduct(id: string): Promise<AdminProduct> {
  const { data } = await apiRequest<AdminProduct>(`/api/v1/admin/products/${id}/publish`, {
    method: 'POST',
  })
  return data
}

export async function unpublishProduct(id: string): Promise<AdminProduct> {
  const { data } = await apiRequest<AdminProduct>(`/api/v1/admin/products/${id}/unpublish`, {
    method: 'POST',
  })
  return data
}

export async function updateFeatured(
  id: string,
  payload: { featured: boolean; featured_rank?: number },
): Promise<AdminProduct> {
  const { data } = await apiRequest<AdminProduct>(`/api/v1/admin/products/${id}/featured`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  })
  return data
}

export async function listChannels(productId: string): Promise<Channel[]> {
  const { data } = await apiRequest<{ items: Channel[] }>(
    `/api/v1/admin/products/${productId}/channels`,
  )
  return data.items
}

export async function createChannel(
  productId: string,
  payload: { slug: string; name: string; description?: string; is_default?: boolean; sort_order?: number },
): Promise<Channel> {
  const { data } = await apiRequest<Channel>(`/api/v1/admin/products/${productId}/channels`, {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function updateChannel(
  id: string,
  payload: {
    slug: string
    name: string
    description?: string
    is_default?: boolean
    sort_order?: number
  },
): Promise<Channel> {
  const { data } = await apiRequest<Channel>(`/api/v1/admin/channels/${id}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  })
  return data
}

export async function deleteChannel(id: string): Promise<void> {
  await apiRequest(`/api/v1/admin/channels/${id}`, { method: 'DELETE' })
}

export async function listReleases(
  productId: string,
  params: { channel_id?: string; status?: string; page?: number; page_size?: number } = {},
): Promise<ListResult<Release>> {
  const result = await apiRequest<{ items: Release[] }>(
    `/api/v1/admin/products/${productId}/releases${buildQuery(params)}`,
  )
  return { items: result.data.items, meta: result.meta }
}

export async function createRelease(productId: string, payload: ReleasePayload): Promise<Release> {
  const { data } = await apiRequest<Release>(`/api/v1/admin/products/${productId}/releases`, {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function getRelease(id: string): Promise<Release> {
  const { data } = await apiRequest<Release>(`/api/v1/admin/releases/${id}`)
  return data
}

export async function updateRelease(
  id: string,
  payload: {
    title: string
    notes_md: string
    mandatory: boolean
    min_supported_version: string | null
    rollout_percent: number
  },
): Promise<Release> {
  const { data } = await apiRequest<Release>(`/api/v1/admin/releases/${id}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  })
  return data
}

export async function deleteRelease(id: string): Promise<void> {
  await apiRequest(`/api/v1/admin/releases/${id}`, { method: 'DELETE' })
}

export async function addArtifact(
  releaseId: string,
  payload: {
    file_id?: string
    url?: string
    name: string
    kind: string
    signature?: string | null
    sort_order?: number
    sha256?: string
    size_bytes?: number
  },
): Promise<Artifact> {
  const { data } = await apiRequest<Artifact>(`/api/v1/admin/releases/${releaseId}/artifacts`, {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function deleteArtifact(releaseId: string, artifactId: string): Promise<void> {
  await apiRequest(`/api/v1/admin/releases/${releaseId}/artifacts/${artifactId}`, {
    method: 'DELETE',
  })
}

export async function publishRelease(id: string): Promise<Release> {
  const { data } = await apiRequest<Release>(`/api/v1/admin/releases/${id}/publish`, {
    method: 'POST',
  })
  return data
}

export async function yankRelease(id: string): Promise<Release> {
  const { data } = await apiRequest<Release>(`/api/v1/admin/releases/${id}/yank`, {
    method: 'POST',
  })
  return data
}

export async function getSettings(): Promise<Record<string, unknown>> {
  const { data } = await apiRequest<SettingsData>('/api/v1/admin/settings')
  return data.values
}

export async function updateSettings(values: Record<string, unknown>): Promise<Record<string, unknown>> {
  const { data } = await apiRequest<SettingsData>('/api/v1/admin/settings', {
    method: 'PUT',
    body: JSON.stringify({ values }),
  })
  return data.values
}

export async function changePassword(
  currentPassword: string,
  newPassword: string,
): Promise<void> {
  await apiRequest('/api/v1/admin/auth/password', {
    method: 'PUT',
    body: JSON.stringify({
      current_password: currentPassword,
      new_password: newPassword,
    }),
  })
}

export interface MfaStatus {
  enabled: boolean
}

export interface MfaSetupData {
  secret: string
  otpauth_uri: string
}

export async function getMfaStatus(): Promise<MfaStatus> {
  const { data } = await apiRequest<MfaStatus>('/api/v1/admin/auth/mfa')
  return data
}

export async function setupMfa(): Promise<MfaSetupData> {
  const { data } = await apiRequest<MfaSetupData>('/api/v1/admin/auth/mfa/setup', {
    method: 'POST',
  })
  return data
}

export async function enableMfa(code: string): Promise<MfaStatus> {
  const { data } = await apiRequest<MfaStatus>('/api/v1/admin/auth/mfa/enable', {
    method: 'POST',
    body: JSON.stringify({ code }),
  })
  return data
}

export async function disableMfa(password: string): Promise<MfaStatus> {
  const { data } = await apiRequest<MfaStatus>('/api/v1/admin/auth/mfa/disable', {
    method: 'POST',
    body: JSON.stringify({ password }),
  })
  return data
}

export interface AuditQueryParams {
  actor_type?: string
  actor_id?: string
  action?: string
  resource_type?: string
  from?: number
  to?: number
  page?: number
  page_size?: number
}

export async function listAuditLogs(params: AuditQueryParams): Promise<ListResult<AuditItem>> {
  const result = await apiRequest<{ items: AuditItem[] }>(
    `/api/v1/admin/audit-logs${buildQuery({ ...params })}`,
  )
  return { items: result.data.items, meta: result.meta }
}

export function auditExportUrl(params: Omit<AuditQueryParams, 'page' | 'page_size'>): string {
  return `/api/v1/admin/audit-logs/export${buildQuery({ ...params })}`
}

export async function initUpload(payload: {
  filename: string
  content_type: string
  size_bytes: number
  sha256: string
  chunk_size?: number
  purpose: string
}): Promise<UploadInitResponse> {
  const { data } = await apiRequest<UploadInitResponse>('/api/v1/admin/uploads/init', {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function getUploadStatus(uploadId: string): Promise<UploadStatus> {
  const { data } = await apiRequest<UploadStatus>(`/api/v1/admin/uploads/${uploadId}`)
  return data
}

export async function completeUpload(uploadId: string): Promise<FileDto> {
  const { data } = await apiRequest<FileDto>(`/api/v1/admin/uploads/${uploadId}/complete`, {
    method: 'POST',
  })
  return data
}

export async function cancelUpload(uploadId: string): Promise<void> {
  await apiRequest(`/api/v1/admin/uploads/${uploadId}`, { method: 'DELETE' })
}

export type { ApiResult }

// ---- M3: dashboard, devices, metrics, ads, notices ----

export interface DashboardOverview {
  products_total: number
  products_published: number
  draft_releases: number
  online_total: number
  installed_total: number
  today_new_installs: number
  today_uninstalls: number
  today_views: number
  today_likes_delta: number
  today_downloads: number
}

export interface LiveProductItem {
  product_id: string
  slug: string
  name: string
  status: string
  online: number
  installed: number
  total_installs: number
  total_uninstalls: number
}

export interface DashboardLiveData {
  generated_at: number
  items: LiveProductItem[]
}

export interface MetricPoint {
  bucket_start_ms: number
  views: number
  likes_delta: number
  downloads: number
  new_installs: number
  uninstalls: number
  peak_online: number
  avg_online: number
}

export interface ProductMetricsData {
  product_id: string
  interval: string
  from: number
  to: number
  items: MetricPoint[]
}

export interface DeviceItem {
  id: string
  product_id: string
  device_id: string
  platform: string
  arch: string
  os_version: string | null
  channel_id: string | null
  current_version: string | null
  first_seen_at: number
  installed_at: number
  last_seen_at: number
  uninstalled_at: number | null
  created_at: number
  updated_at: number
  online: boolean
  state: 'online' | 'offline' | 'uninstalled'
}

export interface DeviceEventItem {
  id: string
  product_id: string
  device_id: string
  event_type: string
  from_version: string | null
  to_version: string | null
  occurred_at: number
  created_at: number
}

export interface SplashAd {
  id: string
  name: string
  product_id: string | null
  platform: string | null
  channel_id: string | null
  min_version: string | null
  max_version: string | null
  media_type: 'image' | 'video'
  media_file_id: string
  click_url: string | null
  start_at: number | null
  end_at: number | null
  weight: number
  priority: number
  enabled: boolean
  impression_count: number
  click_count: number
  created_at: number
  updated_at: number
}

export interface AdditionalTargetingPayload {
  product_id: string | null
  platform: string | null
  channel_id: string | null
  min_version: string | null
  max_version: string | null
  start_at: number | null
  end_at: number | null
}

export interface AdPayload extends AdditionalTargetingPayload {
  name: string
  media_type: 'image' | 'video'
  media_file_id: string
  click_url: string | null
  weight: number
  priority: number
  enabled: boolean
}

export interface NoticeItem {
  id: string
  title: string
  content_md: string
  severity: 'info' | 'warning' | 'critical'
  product_id: string | null
  platform: string | null
  channel_id: string | null
  min_version: string | null
  max_version: string | null
  start_at: number | null
  end_at: number | null
  pinned: boolean
  requires_ack: boolean
  enabled: boolean
  created_at: number
  updated_at: number
}

export interface NoticePayload extends AdditionalTargetingPayload {
  title: string
  content_md: string
  severity: 'info' | 'warning' | 'critical'
  pinned: boolean
  requires_ack: boolean
  enabled: boolean
}

export async function getDashboard(): Promise<DashboardOverview> {
  const { data } = await apiRequest<DashboardOverview>('/api/v1/admin/dashboard')
  return data
}

export async function getDashboardLive(): Promise<DashboardLiveData> {
  const { data } = await apiRequest<DashboardLiveData>('/api/v1/admin/dashboard/live')
  return data
}

export async function getProductMetrics(
  productId: string,
  params: { from?: number; to?: number; interval?: 'hour' | 'day' },
): Promise<ProductMetricsData> {
  const { data } = await apiRequest<ProductMetricsData>(
    `/api/v1/admin/products/${productId}/metrics${buildQuery({
      from: params.from,
      to: params.to,
      interval: params.interval,
    })}`,
  )
  return data
}

export async function listDevices(
  productId: string,
  params: {
    online?: boolean
    version?: string
    channel_id?: string
    q?: string
    page?: number
    page_size?: number
  },
): Promise<ListResult<DeviceItem>> {
  const result = await apiRequest<{ items: DeviceItem[] }>(
    `/api/v1/admin/products/${productId}/devices${buildQuery(params)}`,
  )
  return { items: result.data.items, meta: result.meta }
}

export async function listDeviceEvents(
  productId: string,
  params: { page?: number; page_size?: number } = {},
): Promise<ListResult<DeviceEventItem>> {
  const result = await apiRequest<{ items: DeviceEventItem[] }>(
    `/api/v1/admin/products/${productId}/events${buildQuery(params)}`,
  )
  return { items: result.data.items, meta: result.meta }
}

export async function listAds(): Promise<SplashAd[]> {
  const { data } = await apiRequest<{ items: SplashAd[] }>('/api/v1/admin/splash-ads')
  return data.items
}

export async function createAd(payload: AdPayload): Promise<SplashAd> {
  const { data } = await apiRequest<SplashAd>('/api/v1/admin/splash-ads', {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function updateAd(id: string, payload: AdPayload): Promise<SplashAd> {
  const { data } = await apiRequest<SplashAd>(`/api/v1/admin/splash-ads/${id}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  })
  return data
}

export async function deleteAd(id: string): Promise<void> {
  await apiRequest(`/api/v1/admin/splash-ads/${id}`, { method: 'DELETE' })
}

export async function listNotices(): Promise<NoticeItem[]> {
  const { data } = await apiRequest<{ items: NoticeItem[] }>('/api/v1/admin/notices')
  return data.items
}

export async function createNotice(payload: NoticePayload): Promise<NoticeItem> {
  const { data } = await apiRequest<NoticeItem>('/api/v1/admin/notices', {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function updateNotice(id: string, payload: NoticePayload): Promise<NoticeItem> {
  const { data } = await apiRequest<NoticeItem>(`/api/v1/admin/notices/${id}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  })
  return data
}

export async function deleteNotice(id: string): Promise<void> {
  await apiRequest(`/api/v1/admin/notices/${id}`, { method: 'DELETE' })
}

// ---- M6: Open API keys ----

export interface ApiKeyItem {
  id: string
  name: string
  key_prefix: string
  scopes: string[]
  expires_at: number | null
  last_used_at: number | null
  revoked_at: number | null
  created_at: number
  updated_at: number
}

export interface ApiKeyCreated {
  api_key: ApiKeyItem
  token: string
}

export async function listApiKeys(): Promise<ApiKeyItem[]> {
  const { data } = await apiRequest<{ items: ApiKeyItem[] }>('/api/v1/admin/api-keys')
  return data.items
}

export async function createApiKey(payload: {
  name: string
  scopes: string[]
  expires_at: number | null
}): Promise<ApiKeyCreated> {
  const { data } = await apiRequest<ApiKeyCreated>('/api/v1/admin/api-keys', {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function updateApiKey(
  id: string,
  payload: { name: string; scopes: string[]; expires_at: number | null },
): Promise<ApiKeyItem> {
  const { data } = await apiRequest<ApiKeyItem>(`/api/v1/admin/api-keys/${id}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  })
  return data
}

export async function revokeApiKey(id: string): Promise<void> {
  await apiRequest(`/api/v1/admin/api-keys/${id}`, { method: 'DELETE' })
}
