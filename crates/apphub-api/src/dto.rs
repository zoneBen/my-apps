//! Shared response DTOs and builders for admin and public product views.

use apphub_db::models::{Product, ProductMedia};
use apphub_db::{repo, Database};
use serde::Serialize;

use crate::error::{ApiError, ApiResult};

pub fn admin_file_url(file_id: &str) -> String {
    format!("/api/v1/admin/files/{file_id}")
}

pub fn public_file_url(file_id: &str) -> String {
    format!("/api/v1/public/files/{file_id}")
}

#[derive(Debug, Clone, Serialize)]
pub struct CategoryRef {
    pub id: String,
    pub slug: String,
    pub name: String,
}

pub async fn category_ref(
    db: &mut Database,
    category_id: Option<&str>,
) -> ApiResult<Option<CategoryRef>> {
    let Some(category_id) = category_id else {
        return Ok(None);
    };
    let category = repo::categories::get_category(db, category_id)
        .await
        .map_err(ApiError::from_db)?;
    Ok(category.map(|category| CategoryRef {
        id: category.id,
        slug: category.slug,
        name: category.name,
    }))
}

#[derive(Debug, Serialize)]
pub struct ProductCardDto {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub summary: String,
    #[serde(rename = "type")]
    pub product_type: String,
    pub cover_url: Option<String>,
    pub video_url: Option<String>,
    pub video_poster_url: Option<String>,
    pub category: Option<CategoryRef>,
    pub tags: Vec<String>,
    pub like_count: i64,
    pub view_count: i64,
    pub download_count: i64,
    pub featured: bool,
    pub published_at: Option<i64>,
    pub latest_version: Option<String>,
}

pub async fn public_product_card(
    db: &mut Database,
    product: &Product,
) -> ApiResult<ProductCardDto> {
    let category = category_ref(db, product.category_id.as_deref()).await?;
    let tags = repo::products::list_product_tags(db, &product.id)
        .await
        .map_err(ApiError::from_db)?;
    let latest_version = repo::products::latest_version_for_product(db, &product.id)
        .await
        .map_err(ApiError::from_db)?;
    Ok(ProductCardDto {
        id: product.id.clone(),
        slug: product.slug.clone(),
        name: product.name.clone(),
        summary: product.summary.clone(),
        product_type: product.product_type.clone(),
        cover_url: product.cover_file_id.as_deref().map(public_file_url),
        video_url: product.video_file_id.as_deref().map(public_file_url),
        video_poster_url: product.video_poster_file_id.as_deref().map(public_file_url),
        category,
        tags,
        like_count: product.like_count,
        view_count: product.view_count,
        download_count: product.download_count,
        featured: product.featured,
        published_at: product.published_at,
        latest_version,
    })
}

#[derive(Debug, Serialize)]
pub struct GalleryItemDto {
    pub kind: String,
    pub url: String,
    pub poster_url: Option<String>,
    pub alt: String,
}

#[derive(Debug, Serialize)]
pub struct ReleaseSummaryDto {
    pub channel: String,
    pub version: String,
    pub platform: String,
    pub arch: String,
    pub published_at: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ProductDetailDto {
    #[serde(flatten)]
    pub card: ProductCardDto,
    pub description_md: String,
    pub gallery: Vec<GalleryItemDto>,
    pub releases_summary: Vec<ReleaseSummaryDto>,
    pub related_products: Vec<ProductCardDto>,
    pub liked: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

pub async fn public_product_detail(
    db: &mut Database,
    product: &Product,
    liked: bool,
) -> ApiResult<ProductDetailDto> {
    let card = public_product_card(db, product).await?;
    let media = repo::products::list_product_media(db, &product.id)
        .await
        .map_err(ApiError::from_db)?;
    let gallery = media
        .into_iter()
        .map(|item| GalleryItemDto {
            kind: item.kind,
            url: public_file_url(&item.file_id),
            poster_url: item.poster_file_id.as_deref().map(public_file_url),
            alt: item.alt_text,
        })
        .collect();
    let summaries = repo::products::release_summaries(db, &product.id)
        .await
        .map_err(ApiError::from_db)?;
    let releases_summary = summaries
        .into_iter()
        .map(|summary| ReleaseSummaryDto {
            channel: summary.channel_slug,
            version: summary.version,
            platform: summary.platform,
            arch: summary.arch,
            published_at: summary.published_at,
        })
        .collect();
    let related = repo::products::list_published_related_products(db, &product.id)
        .await
        .map_err(ApiError::from_db)?;
    let mut related_products = Vec::with_capacity(related.len());
    for item in &related {
        related_products.push(public_product_card(db, item).await?);
    }
    Ok(ProductDetailDto {
        card,
        description_md: product.description_md.clone(),
        gallery,
        releases_summary,
        related_products,
        liked,
        created_at: product.created_at,
        updated_at: product.updated_at,
    })
}

#[derive(Debug, Serialize)]
pub struct AdminProductListItemDto {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub summary: String,
    #[serde(rename = "type")]
    pub product_type: String,
    pub status: String,
    pub category_id: Option<String>,
    pub featured: bool,
    pub featured_rank: i64,
    pub hidden: bool,
    pub cover_file_id: Option<String>,
    pub cover_url: Option<String>,
    pub app_key: String,
    pub like_count: i64,
    pub view_count: i64,
    pub download_count: i64,
    pub published_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<&Product> for AdminProductListItemDto {
    fn from(product: &Product) -> Self {
        Self {
            id: product.id.clone(),
            slug: product.slug.clone(),
            name: product.name.clone(),
            summary: product.summary.clone(),
            product_type: product.product_type.clone(),
            status: product.status.clone(),
            category_id: product.category_id.clone(),
            featured: product.featured,
            featured_rank: product.featured_rank,
            hidden: product.hidden,
            cover_file_id: product.cover_file_id.clone(),
            cover_url: product.cover_file_id.as_deref().map(admin_file_url),
            app_key: product.app_key.clone(),
            like_count: product.like_count,
            view_count: product.view_count,
            download_count: product.download_count,
            published_at: product.published_at,
            created_at: product.created_at,
            updated_at: product.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AdminMediaDto {
    pub id: String,
    pub kind: String,
    pub file_id: String,
    pub poster_file_id: Option<String>,
    pub alt_text: String,
    pub sort_order: i64,
    pub url: String,
    pub poster_url: Option<String>,
}

impl From<&ProductMedia> for AdminMediaDto {
    fn from(media: &ProductMedia) -> Self {
        Self {
            id: media.id.clone(),
            kind: media.kind.clone(),
            file_id: media.file_id.clone(),
            poster_file_id: media.poster_file_id.clone(),
            alt_text: media.alt_text.clone(),
            sort_order: media.sort_order,
            url: admin_file_url(&media.file_id),
            poster_url: media.poster_file_id.as_deref().map(admin_file_url),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct RelatedProductRef {
    pub id: String,
    pub slug: String,
    pub name: String,
    #[serde(rename = "type")]
    pub product_type: String,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct AdminProductDto {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub description_md: String,
    #[serde(rename = "type")]
    pub product_type: String,
    pub status: String,
    pub category_id: Option<String>,
    pub category: Option<CategoryRef>,
    pub cover_file_id: Option<String>,
    pub cover_url: Option<String>,
    pub video_file_id: Option<String>,
    pub video_url: Option<String>,
    pub video_poster_file_id: Option<String>,
    pub video_poster_url: Option<String>,
    pub featured: bool,
    pub featured_rank: i64,
    pub hidden: bool,
    pub app_key: String,
    pub require_client_signature: bool,
    pub signing_public_key: Option<String>,
    pub like_count: i64,
    pub view_count: i64,
    pub download_count: i64,
    pub hot_score: f64,
    pub published_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub tags: Vec<String>,
    pub media: Vec<AdminMediaDto>,
    pub related_products: Vec<RelatedProductRef>,
}

pub async fn admin_product_detail(
    db: &mut Database,
    product: &Product,
) -> ApiResult<AdminProductDto> {
    let category = category_ref(db, product.category_id.as_deref()).await?;
    let tags = repo::products::list_product_tags(db, &product.id)
        .await
        .map_err(ApiError::from_db)?;
    let media = repo::products::list_product_media(db, &product.id)
        .await
        .map_err(ApiError::from_db)?;
    let related = repo::products::list_related_products(db, &product.id)
        .await
        .map_err(ApiError::from_db)?;
    let related_products = related
        .iter()
        .map(|item| RelatedProductRef {
            id: item.id.clone(),
            slug: item.slug.clone(),
            name: item.name.clone(),
            product_type: item.product_type.clone(),
            status: item.status.clone(),
        })
        .collect();
    Ok(AdminProductDto {
        id: product.id.clone(),
        slug: product.slug.clone(),
        name: product.name.clone(),
        summary: product.summary.clone(),
        description_md: product.description_md.clone(),
        product_type: product.product_type.clone(),
        status: product.status.clone(),
        category_id: product.category_id.clone(),
        category,
        cover_file_id: product.cover_file_id.clone(),
        cover_url: product.cover_file_id.as_deref().map(admin_file_url),
        video_file_id: product.video_file_id.clone(),
        video_url: product.video_file_id.as_deref().map(admin_file_url),
        video_poster_file_id: product.video_poster_file_id.clone(),
        video_poster_url: product.video_poster_file_id.as_deref().map(admin_file_url),
        featured: product.featured,
        featured_rank: product.featured_rank,
        hidden: product.hidden,
        app_key: product.app_key.clone(),
        require_client_signature: product.require_client_signature,
        signing_public_key: product.signing_public_key.clone(),
        like_count: product.like_count,
        view_count: product.view_count,
        download_count: product.download_count,
        hot_score: product.hot_score,
        published_at: product.published_at,
        created_at: product.created_at,
        updated_at: product.updated_at,
        tags,
        media: media.iter().map(AdminMediaDto::from).collect(),
        related_products,
    })
}
