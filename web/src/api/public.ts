import { apiRequest, type ApiResult } from './http'

export interface ProductCard {
  id: string
  slug: string
  name: string
  summary: string
  type: string
  cover_url: string | null
  video_url?: string | null
  video_poster_url?: string | null
  like_count: number
  view_count: number
  download_count: number
  featured?: boolean
  published_at: number | null
  latest_version?: string | null
  tags: string[]
  category?: { id: string; slug: string; name: string } | null
}

export interface HomeData {
  featured: ProductCard[]
  latest: ProductCard[]
  hot: ProductCard[]
}

export interface ProductListData {
  items: ProductCard[]
}

export interface GalleryItem {
  kind: string
  url: string
  poster_url: string | null
  alt: string
}

export interface ReleaseSummary {
  channel: string
  version: string
  platform: string
  arch: string
  published_at: number | null
}

export interface PublicProductDetail extends ProductCard {
  description_md: string
  gallery: GalleryItem[]
  releases_summary: ReleaseSummary[]
  related_products: ProductCard[]
  liked?: boolean
  created_at: number
  updated_at: number
}

export interface LikeResult {
  liked: boolean
  like_count: number
}

export interface ViewResult {
  counted: boolean
}

export interface PublicCategory {
  id: string
  slug: string
  name: string
  parent_id: string | null
  sort_order: number
}

export interface PublicArtifact {
  id: string
  name: string
  kind: string
  size_bytes: number
  sha256: string
  signature: string | null
  download_count: number
  is_external: boolean
  download_url: string
}

export interface PublicRelease {
  id: string
  channel: string
  version: string
  platform: string
  arch: string
  title: string
  notes_md: string
  mandatory: boolean
  min_supported_version: string | null
  rollout_percent: number
  published_at: number | null
  artifacts: PublicArtifact[]
}

export function fetchCategories(): Promise<ApiResult<{ items: PublicCategory[] }>> {
  return apiRequest<{ items: PublicCategory[] }>('/api/v1/public/categories')
}

export function fetchProductDetail(
  slug: string,
  visitorId?: string,
): Promise<ApiResult<PublicProductDetail>> {
  const headers: HeadersInit = visitorId ? { 'X-Visitor-Id': visitorId } : {}
  return apiRequest<PublicProductDetail>(
    `/api/v1/public/products/${encodeURIComponent(slug)}`,
    { headers },
  )
}

export function likeProduct(slug: string, visitorId: string): Promise<ApiResult<LikeResult>> {
  return apiRequest<LikeResult>(
    `/api/v1/public/products/${encodeURIComponent(slug)}/like`,
    { method: 'POST', headers: { 'X-Visitor-Id': visitorId } },
  )
}

export function unlikeProduct(slug: string, visitorId: string): Promise<ApiResult<LikeResult>> {
  return apiRequest<LikeResult>(
    `/api/v1/public/products/${encodeURIComponent(slug)}/like`,
    { method: 'DELETE', headers: { 'X-Visitor-Id': visitorId } },
  )
}

export function reportProductView(
  slug: string,
  visitorId: string,
): Promise<ApiResult<ViewResult>> {
  return apiRequest<ViewResult>(
    `/api/v1/public/products/${encodeURIComponent(slug)}/view`,
    { method: 'POST', headers: { 'X-Visitor-Id': visitorId } },
  )
}

export function fetchProductReleases(slug: string): Promise<ApiResult<{ items: PublicRelease[] }>> {
  return apiRequest<{ items: PublicRelease[] }>(
    `/api/v1/public/products/${encodeURIComponent(slug)}/releases`,
  )
}

export interface ProductListQuery {
  q?: string
  type?: string
  category?: string
  sort?: string
  page?: number
  page_size?: number
}

function buildQuery(params: Record<string, string | number | undefined>): string {
  const search = new URLSearchParams()
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== '') search.set(key, String(value))
  }
  const query = search.toString()
  return query ? `?${query}` : ''
}

export function fetchHome(): Promise<ApiResult<HomeData>> {
  return apiRequest<HomeData>('/api/v1/public/home')
}

export function fetchProducts(params: ProductListQuery): Promise<ApiResult<ProductListData>> {
  const query = buildQuery({
    q: params.q,
    type: params.type,
    category: params.category,
    sort: params.sort,
    page: params.page,
    page_size: params.page_size,
  })
  return apiRequest<ProductListData>(`/api/v1/public/products${query}`)
}
