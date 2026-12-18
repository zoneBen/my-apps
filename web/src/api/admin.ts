import { apiRequest, type ApiMeta, type ApiResult } from './http'

export interface Category {
  id: string
  slug: string
  name: string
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
  cover_file_id: string | null
  video_file_id?: string | null
  video_poster_file_id?: string | null
  media?: MediaInput[]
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
  file_id: string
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

export async function createCategory(payload: { slug: string; name: string; sort_order?: number }): Promise<Category> {
  const { data } = await apiRequest<Category>('/api/v1/admin/categories', {
    method: 'POST',
    body: JSON.stringify(payload),
  })
  return data
}

export async function updateCategory(
  id: string,
  payload: { slug: string; name: string; sort_order?: number },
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
  payload: { file_id: string; name: string; kind: string; signature?: string | null; sort_order?: number },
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

export async function listAuditLogs(params: {
  actor_type?: string
  action?: string
  resource_type?: string
  page?: number
  page_size?: number
}): Promise<ListResult<AuditItem>> {
  const result = await apiRequest<{ items: AuditItem[] }>(
    `/api/v1/admin/audit-logs${buildQuery(params)}`,
  )
  return { items: result.data.items, meta: result.meta }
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
