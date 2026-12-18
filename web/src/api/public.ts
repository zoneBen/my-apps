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
}

export interface HomeData {
  featured: ProductCard[]
  latest: ProductCard[]
  hot: ProductCard[]
}

export interface ProductListData {
  items: ProductCard[]
}

export interface ProductListQuery {
  q?: string
  type?: string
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
    sort: params.sort,
    page: params.page,
    page_size: params.page_size,
  })
  return apiRequest<ProductListData>(`/api/v1/public/products${query}`)
}
