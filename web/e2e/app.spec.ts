import { readFileSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'

const ADMIN_USER = 'admin'
const ADMIN_PASSWORD = 'Admin12345678'

const PNG_BYTES = Buffer.from([
  0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
  0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
  0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
  0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
  0x42, 0x60, 0x82,
])

async function loginAdmin(page: Page): Promise<void> {
  await page.goto('/admin')
  await page.waitForURL(/\/admin\/login/)
  await page.locator('input[placeholder="admin"]').fill(ADMIN_USER)
  await page.locator('input[placeholder="请输入密码"]').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: '登录' }).click()
  await page.waitForURL((url) => url.pathname === '/admin/dashboard')
}

async function confirmMessageBox(page: Page): Promise<void> {
  const confirm = page.locator('.el-message-box__btns .el-button--primary')
  await confirm.waitFor()
  await confirm.click()
}

async function uploadViaFileChooser(
  page: Page,
  buttonName: string,
  file: { name: string; mimeType: string; buffer: Buffer },
): Promise<void> {
  const chooserPromise = page.waitForEvent('filechooser')
  await page.getByRole('button', { name: buttonName }).click()
  const chooser = await chooserPromise
  await chooser.setFiles(file)
  await page.getByText(`已上传：${file.name}`).first().waitFor()
}

test('visitor can browse, search, like and download a published product; admin creates it via UI', async ({
  page,
}) => {
  const productName = 'E2E 演示固件'
  const productSlug = 'e2e-fw'
  const artifactName = 'e2e-artifact.bin'
  const artifactBytes = Buffer.from('e2e-artifact-payload')

  await loginAdmin(page)

  // Create a product draft via admin UI.
  await page.goto('/admin/products')
  await page.getByRole('button', { name: '新建产品' }).click()
  await page.waitForURL(/\/admin\/products\/new$/)
  await page.locator('input[placeholder="如 演示固件"]').fill(productName)
  await page.locator('input[placeholder="小写字母、数字、连字符，如 fw-demo"]').fill(productSlug)
  await page.locator('textarea[placeholder="支持 Markdown 语法"]').fill('# 简介\n\nE2E 测试产品')
  await page.locator('input[placeholder="用逗号分隔，如 Linux, 工具"]').fill('e2e, firmware')
  await uploadViaFileChooser(page, '上传封面', {
    name: 'cover.png',
    mimeType: 'image/png',
    buffer: PNG_BYTES,
  })
  await page.getByRole('button', { name: '创建产品' }).first().click()
  await page.waitForURL(/\/admin\/products\/[^/]+\/edit$/)
  await expect(page.locator('.app-key-input input')).toHaveValue(/^ak_/)

  // Create a release draft, upload an artifact, publish the release.
  await page.goto('/admin/products')
  const productRow = page.locator('.el-table__row', { hasText: productName }).first()
  await productRow.waitFor()
  await productRow.getByRole('button', { name: '编辑', exact: true }).click()
  await page.waitForURL(/\/admin\/products\/[^/]+\/edit$/)
  await page.getByRole('button', { name: '版本与发布' }).click()
  await page.waitForURL(/\/admin\/products\/[^/]+\/releases$/)

  await page.getByRole('button', { name: '新建发布草稿' }).click()
  const dialog = page.locator('.el-dialog', { hasText: '新建发布草稿' })
  await dialog.waitFor()
  await dialog.locator('.el-select').first().click()
  await page.getByRole('option', { name: /稳定版/ }).click()
  await dialog.locator('input[placeholder="如 1.2.0 或 1.2.0-beta.1"]').fill('1.0.0')
  await dialog.locator('.el-select').nth(1).click()
  await page.getByRole('option', { name: 'firmware', exact: true }).click()
  await dialog.locator('.el-select').nth(2).click()
  await page.getByRole('option', { name: 'arm64', exact: true }).click()
  await dialog.locator('input[placeholder="版本标题"]').fill('1.0.0 正式版')
  await dialog.getByRole('button', { name: '创建草稿' }).click()
  await expect(dialog).toBeHidden()
  await expect(page.locator('.releases-grid')).toContainText('v1.0.0')

  await uploadViaFileChooser(page, '上传并添加制品', {
    name: artifactName,
    mimeType: 'application/octet-stream',
    buffer: artifactBytes,
  })
  await expect(page.locator('.el-table').filter({ hasText: '文件名' })).toContainText(artifactName)

  await page.getByRole('button', { name: '发布版本' }).click()
  await confirmMessageBox(page)
  await expect(page.locator('.detail-head')).toContainText('已发布')

  // Publish (list) the product itself.
  await page.goto('/admin/products')
  const rowAfterRelease = page.locator('.el-table__row', { hasText: productName }).first()
  await rowAfterRelease.waitFor()
  await rowAfterRelease.getByRole('button', { name: '发布', exact: true }).click()
  await expect(rowAfterRelease).toContainText('已发布')

  // Public home shows the latest product.
  await page.goto('/')
  await expect(page.getByText(productName).first()).toBeVisible()

  // Public list search finds the product and navigates to detail.
  await page.goto('/products')
  const searchInput = page.locator('input[placeholder="搜索产品名称或简介…"]')
  await searchInput.fill('E2E')
  await expect(page.locator('.product-card', { hasText: productName })).toBeVisible()
  await page.locator('.product-card', { hasText: productName }).click()
  await page.waitForURL(new RegExp(`/products/${productSlug}$`))
  await expect(page.locator('h1')).toHaveText(productName)

  // Anonymous like toggles and increments.
  const likeButton = page.locator('.like-button')
  await expect(likeButton).toContainText('点赞')
  await likeButton.click()
  await expect(likeButton).toContainText('已赞')
  await expect(likeButton).toContainText('1')

  // Download artifact and verify bytes.
  const downloadLink = page.getByRole('link', { name: '下载' })
  await expect(downloadLink).toBeVisible()
  const [download] = await Promise.all([page.waitForEvent('download'), downloadLink.click()])
  expect(download.suggestedFilename()).toBe(artifactName)
  const downloadPath = await download.path()
  expect(downloadPath).toBeTruthy()
  expect(readFileSync(downloadPath as string).equals(artifactBytes)).toBe(true)
})

test('AI key uploads a draft, human publishes it, and the client sees the upgrade', async ({
  page,
  request,
}) => {
  const artifactBytes = Buffer.from('ai-e2e-firmware-payload-1.0.0')
  const slug = 'ai-e2e-fw'

  await loginAdmin(page)

  // Create an "AI upload (draft only)" key in the admin UI and read the one-time token.
  await page.goto('/admin/api-keys')
  await page.getByRole('button', { name: '创建密钥' }).click()
  const createDialog = page.locator('.el-dialog', { hasText: '创建 API Key' })
  await createDialog.waitFor()
  await createDialog.locator('input[placeholder="如：AI 助手 - 固件上传"]').fill('E2E AI 助手')
  await createDialog.getByRole('button', { name: '创建', exact: true }).click()
  const tokenDialog = page.locator('.el-dialog', { hasText: '请立即保存 API Key' })
  await tokenDialog.waitFor()
  const token = await tokenDialog.locator('.token-input input').inputValue()
  expect(token.startsWith('ahk_')).toBeTruthy()
  expect(token.length).toBe(47)
  await tokenDialog.getByRole('button', { name: '我已保存' }).click()
  await expect(page.locator('.el-table')).toContainText('E2E AI 助手')
  await expect(page.locator('.el-table')).toContainText(token.slice(0, 12))

  const bearer = { authorization: `Bearer ${token}` }

  // AI creates a product draft via Open API.
  const productResp = await request.post('/api/v1/open/products', {
    headers: bearer,
    data: { slug, name: 'AI E2E 固件', type: 'firmware', summary: 'AI 助手创建' },
  })
  expect(productResp.ok()).toBeTruthy()
  const product = (await productResp.json()).data
  const productId = product.id as string
  expect(product.status).toBe('draft')

  // One-shot multipart upload.
  const uploadResp = await request.post('/api/v1/open/uploads', {
    headers: bearer,
    multipart: {
      purpose: 'artifact',
      file: {
        name: 'ai-e2e.bin',
        mimeType: 'application/octet-stream',
        buffer: artifactBytes,
      },
    },
  })
  expect(uploadResp.ok()).toBeTruthy()
  const uploaded = (await uploadResp.json()).data
  const fileId = uploaded.file_id as string
  expect(uploaded.file.visibility).toBe('private')

  // AI creates a release draft (idempotency key makes retries safe).
  const releaseResp = await request.post(`/api/v1/open/products/${productId}/releases`, {
    headers: { ...bearer, 'idempotency-key': 'e2e-ai-release-1' },
    data: {
      channel: 'stable',
      version: '1.0.0',
      platform: 'firmware',
      arch: 'arm64',
      title: 'AI 1.0.0',
      artifacts: [{ file_id: fileId, name: 'ai-e2e.bin', kind: 'firmware' }],
    },
  })
  expect(releaseResp.ok()).toBeTruthy()
  const release = (await releaseResp.json()).data
  const releaseId = release.id as string
  expect(release.status).toBe('draft')

  // Draft-only key cannot publish.
  const forbiddenPublish = await request.post(`/api/v1/open/releases/${releaseId}/publish`, {
    headers: bearer,
  })
  expect(forbiddenPublish.status()).toBe(403)

  // Artifact is still private before human approval.
  const privateDownload = await request.get(`/api/v1/public/files/${fileId}`)
  expect(privateDownload.status()).toBe(404)

  // Human administrator publishes release and product through the admin session.
  const meResp = await page.request.get('/api/v1/admin/auth/me')
  expect(meResp.ok()).toBeTruthy()
  const csrf = (await meResp.json()).data.csrf_token as string
  const publishRelease = await page.request.post(`/api/v1/admin/releases/${releaseId}/publish`, {
    headers: { 'x-csrf-token': csrf },
  })
  expect(publishRelease.ok()).toBeTruthy()
  const publishProduct = await page.request.post(`/api/v1/admin/products/${productId}/publish`, {
    headers: { 'x-csrf-token': csrf },
  })
  expect(publishProduct.ok()).toBeTruthy()

  // Public API exposes the product, release and downloadable artifact.
  const publicProduct = await request.get(`/api/v1/public/products/${slug}`)
  expect(publicProduct.ok()).toBeTruthy()
  expect((await publicProduct.json()).data.name).toBe('AI E2E 固件')
  const publicReleases = await request.get(`/api/v1/public/products/${slug}/releases`)
  const releaseItems = (await publicReleases.json()).data.items as Array<{
    version: string
    artifacts: Array<{ download_url: string }>
  }>
  expect(releaseItems[0].version).toBe('1.0.0')
  const publicDownload = await request.get(releaseItems[0].artifacts[0].download_url)
  expect(publicDownload.ok()).toBeTruthy()
  expect((await publicDownload.body()).equals(artifactBytes)).toBe(true)

  // Client protocol sees the upgrade and can download the artifact.
  const adminProduct = await page.request.get(`/api/v1/admin/products/${productId}`)
  const appKey = (await adminProduct.json()).data.app_key as string
  const checkResp = await request.post('/api/v1/client/updates/check', {
    headers: { 'x-app-key': appKey, 'x-device-id': 'e2e-device-0001' },
    data: { current_version: '0.9.0', platform: 'firmware', arch: 'arm64' },
  })
  expect(checkResp.ok()).toBeTruthy()
  const update = (await checkResp.json()).data
  expect(update.update_available).toBe(true)
  expect(update.release.version).toBe('1.0.0')
  const artifactUrl = update.release.artifacts[0].download_url as string
  const clientDownload = await request.get(artifactUrl)
  expect(clientDownload.ok()).toBeTruthy()
  expect((await clientDownload.body()).equals(artifactBytes)).toBe(true)
})

test('admin creates, edits and deletes product categories; product form and public filter pick them up', async ({
  page,
}) => {
  await loginAdmin(page)

  // Create a category from the management page.
  await page.goto('/admin/categories')
  await page.getByRole('button', { name: '新建分类' }).click()
  const createDialog = page.locator('.el-dialog', { hasText: '新建分类' })
  await createDialog.waitFor()
  await createDialog.locator('input[placeholder="如：工具链"]').fill('工具链')
  await createDialog.locator('input[placeholder="如：tools"]').fill('tools')
  await createDialog.getByRole('button', { name: '创建', exact: true }).click()
  await expect(createDialog).toBeHidden()

  const row = page.locator('.el-table__row', { hasText: '工具链' }).first()
  await expect(row).toContainText('tools')

  // Edit name and slug.
  await row.getByRole('button', { name: '编辑', exact: true }).click()
  const editDialog = page.locator('.el-dialog', { hasText: '编辑分类' })
  await editDialog.waitFor()
  await editDialog.locator('input[placeholder="如：工具链"]').fill('开发工具')
  await editDialog.locator('input[placeholder="如：tools"]').fill('dev-tools')
  await editDialog.getByRole('button', { name: '保存', exact: true }).click()
  await expect(editDialog).toBeHidden()

  const updatedRow = page.locator('.el-table__row', { hasText: '开发工具' }).first()
  await expect(updatedRow).toContainText('dev-tools')

  // Create a child category under the edited category (tree parent selection).
  await page.getByRole('button', { name: '新建分类' }).click()
  const childDialog = page.locator('.el-dialog', { hasText: '新建分类' })
  await childDialog.waitFor()
  await childDialog.locator('input[placeholder="如：工具链"]').fill('子工具')
  await childDialog.locator('input[placeholder="如：tools"]').fill('sub-tools')
  await childDialog.locator('.el-select').first().click()
  await page.getByRole('option', { name: /开发工具/ }).click()
  await childDialog.getByRole('button', { name: '创建', exact: true }).click()
  await expect(childDialog).toBeHidden()
  await expect(page.locator('.el-table')).toContainText('子工具')

  // Product editor category selector lists the new category.
  await page.goto('/admin/products/new')
  const categorySelect = page.locator('.el-select').filter({ hasText: '未分类' }).first()
  await categorySelect.click()
  await expect(page.getByRole('option', { name: /开发工具/ })).toBeVisible()
  await page.keyboard.press('Escape')

  // Public catalog filter exposes the category option.
  await page.goto('/products')
  await expect(
    page.locator('select[aria-label="按分类筛选"] option', { hasText: '开发工具' }),
  ).toHaveCount(1)

  // Delete the category and confirm it disappears from the admin table.
  await page.goto('/admin/categories')
  const deleteRow = page.locator('.el-table__row', { hasText: '开发工具' }).first()
  await deleteRow.waitFor()
  await deleteRow.getByRole('button', { name: '删除', exact: true }).click()
  await confirmMessageBox(page)
  await expect(page.locator('.el-table')).not.toContainText('开发工具')
  await expect(page.locator('.el-table')).toContainText('子工具')
})

test('admin links related products and external artifact links; home exposes tutorials', async ({
  page,
}) => {
  await loginAdmin(page)

  const meResp = await page.request.get('/api/v1/admin/auth/me')
  expect(meResp.ok()).toBeTruthy()
  const csrf = (await meResp.json()).data.csrf_token as string
  const authHeaders = { 'x-csrf-token': csrf }

  async function createProduct(slug: string, name: string, type: string): Promise<string> {
    const resp = await page.request.post('/api/v1/admin/products', {
      headers: authHeaders,
      data: { slug, name, type, summary: '关联与链接制品测试', description_md: '' },
    })
    expect(resp.ok()).toBeTruthy()
    return (await resp.json()).data.id as string
  }

  const firmwareId = await createProduct('rel-fw', '关联固件', 'firmware')
  const imageId = await createProduct('rel-image', '关联镜像', 'image')

  // Create a release draft for the image product via UI.
  await page.goto(`/admin/products/${imageId}/releases`)
  await page.getByRole('button', { name: '新建发布草稿' }).click()
  const createDialog = page.locator('.el-dialog', { hasText: '新建发布草稿' })
  await createDialog.waitFor()
  await createDialog.locator('input[placeholder="如 1.2.0 或 1.2.0-beta.1"]').fill('1.0.0')
  await createDialog.getByRole('button', { name: '创建草稿' }).click()
  await expect(createDialog).toBeHidden()

  // Add an external link artifact through the dialog.
  await page.getByRole('button', { name: '添加链接制品' }).click()
  const linkDialog = page.locator('.el-dialog', { hasText: '添加链接制品' })
  await linkDialog.waitFor()
  await linkDialog.locator('input[placeholder="如：fw-1.3.0.bin"]').fill('image-1.0.0.img')
  await linkDialog
    .locator('input[placeholder="https://downloads.example.com/fw-1.3.0.bin"]')
    .fill('https://downloads.example.com/image-1.0.0.img')
  await linkDialog.getByRole('button', { name: '添加', exact: true }).click()
  await expect(linkDialog).toBeHidden()

  const artifactTable = page.locator('.el-table').filter({ hasText: '文件名' })
  await expect(artifactTable).toContainText('image-1.0.0.img')
  await expect(artifactTable).toContainText('外链')

  // Publish release and product.
  await page.getByRole('button', { name: '发布版本' }).click()
  await confirmMessageBox(page)
  await expect(page.locator('.detail-head')).toContainText('已发布')
  const publishResp = await page.request.post(`/api/v1/admin/products/${imageId}/publish`, {
    headers: authHeaders,
  })
  expect(publishResp.ok()).toBeTruthy()

  // Edit the firmware product and select the image product as related.
  await page.goto(`/admin/products/${firmwareId}/edit`)
  await page.locator('.related-select').click()
  await page.getByRole('option', { name: /关联镜像/ }).click()
  await page.keyboard.press('Escape')
  await Promise.all([
    page.waitForResponse(
      (resp) =>
        resp.url().includes(`/api/v1/admin/products/${firmwareId}`) &&
        resp.request().method() === 'PUT',
    ),
    page.getByRole('button', { name: '保存修改' }).first().click(),
  ])

  // Publish the firmware product with a link release so the public detail is visible.
  const fwChannelsResp = await page.request.get(`/api/v1/admin/products/${firmwareId}/channels`)
  expect(fwChannelsResp.ok()).toBeTruthy()
  const fwChannelId = (await fwChannelsResp.json()).data.items[0].id as string
  const fwReleaseResp = await page.request.post(`/api/v1/admin/products/${firmwareId}/releases`, {
    headers: authHeaders,
    data: {
      channel_id: fwChannelId,
      version: '1.0.0',
      platform: 'firmware',
      arch: 'arm64',
      title: '1.0.0',
      artifacts: [
        {
          url: 'https://downloads.example.com/fw-1.0.0.bin',
          name: 'fw-1.0.0.bin',
          kind: 'firmware',
        },
      ],
    },
  })
  expect(fwReleaseResp.ok()).toBeTruthy()
  const fwReleaseId = (await fwReleaseResp.json()).data.id as string
  const fwPublishReleaseResp = await page.request.post(
    `/api/v1/admin/releases/${fwReleaseId}/publish`,
    { headers: authHeaders },
  )
  expect(fwPublishReleaseResp.ok()).toBeTruthy()
  const fwPublishResp = await page.request.post(
    `/api/v1/admin/products/${firmwareId}/publish`,
    { headers: authHeaders },
  )
  expect(fwPublishResp.ok()).toBeTruthy()

  // Public firmware detail shows the related product.
  await page.goto('/products/rel-fw', { waitUntil: 'networkidle' })
  await expect(page.locator('.related-grid')).toContainText('关联镜像')

  // Relations are directional: the image detail does not show the firmware.
  await page.goto('/products/rel-image', { waitUntil: 'networkidle' })
  await expect(page.locator('.related-grid')).toHaveCount(0)

  // Public image detail exposes the external link artifact.
  const downloadLink = page.locator('.artifact-list a', { hasText: '下载' })
  await expect(downloadLink).toHaveAttribute(
    'href',
    'https://downloads.example.com/image-1.0.0.img',
  )
  await expect(downloadLink).toHaveAttribute('target', '_blank')

  // Home page links to the tutorial hub with two separate tutorial pages.
  await page.goto('/', { waitUntil: 'networkidle' })
  await page.getByRole('link', { name: '教程', exact: true }).first().click()
  await page.waitForURL(/\/tutorials$/)
  await expect(page.locator('h1')).toHaveText('接入教程')
  const hubCards = page.locator('.tutorial-quick--hub .quick-card')
  await expect(hubCards).toHaveCount(2)

  await hubCards.filter({ hasText: 'AI 助手发布教程' }).click()
  await page.waitForURL(/\/tutorials\/ai-publish$/)
  await expect(page.locator('h1')).toHaveText('AI 助手发布教程')
  await expect(page.getByText('创建发布草稿').first()).toBeVisible()
  await expect(page.getByText('管理员审核并发布（人工流程）').first()).toBeVisible()
  await expect(page.locator('.tutorial-boundary')).toContainText('程序接入教程')

  await page.locator('.tutorial-back').click()
  await page.waitForURL(/\/tutorials$/)
  await hubCards.filter({ hasText: '程序接入教程' }).click()
  await page.waitForURL(/\/tutorials\/client-integration$/)
  await expect(page.locator('h1')).toHaveText('程序接入教程')
  await expect(page.getByText('心跳（POST /api/v1/client/heartbeat）').first()).toBeVisible()
  await expect(
    page.getByText('卸载上报（POST /api/v1/client/devices/uninstall）').first(),
  ).toBeVisible()
  await expect(page.getByText('开屏广告（GET /api/v1/client/splash-ad）').first()).toBeVisible()
  await expect(page.getByText('安全通知（GET /api/v1/client/notices）').first()).toBeVisible()
  await expect(page.locator('.tutorial-boundary')).toContainText('AI 助手发布教程')
})

test('admin can hide a product from listings and republish an archived product', async ({
  page,
}) => {
  await loginAdmin(page)
  const meResp = await page.request.get('/api/v1/admin/auth/me')
  expect(meResp.ok()).toBeTruthy()
  const csrf = (await meResp.json()).data.csrf_token as string
  const authHeaders = { 'x-csrf-token': csrf }

  const createResp = await page.request.post('/api/v1/admin/products', {
    headers: authHeaders,
    data: {
      slug: 'hidden-fw',
      name: '隐藏演示固件',
      type: 'firmware',
      summary: '隐藏与重新发布测试',
      description_md: '',
    },
  })
  expect(createResp.ok()).toBeTruthy()
  const product = (await createResp.json()).data
  const productId = product.id as string

  const channelsResp = await page.request.get(`/api/v1/admin/products/${productId}/channels`)
  expect(channelsResp.ok()).toBeTruthy()
  const channelId = (await channelsResp.json()).data.items[0].id as string
  const releaseResp = await page.request.post(`/api/v1/admin/products/${productId}/releases`, {
    headers: authHeaders,
    data: {
      channel_id: channelId,
      version: '1.0.0',
      platform: 'firmware',
      arch: 'arm64',
      title: '1.0.0',
      artifacts: [
        {
          url: 'https://downloads.example.com/hidden-fw-1.0.0.bin',
          name: 'hidden-fw-1.0.0.bin',
          kind: 'firmware',
        },
      ],
    },
  })
  expect(releaseResp.ok()).toBeTruthy()
  const releaseId = (await releaseResp.json()).data.id as string
  expect(
    (
      await page.request.post(`/api/v1/admin/releases/${releaseId}/publish`, {
        headers: authHeaders,
      })
    ).ok(),
  ).toBeTruthy()
  expect(
    (
      await page.request.post(`/api/v1/admin/products/${productId}/publish`, {
        headers: authHeaders,
      })
    ).ok(),
  ).toBeTruthy()

  // Product edit exposes the AppKey and allows hiding the product.
  await page.goto(`/admin/products/${productId}/edit`, { waitUntil: 'networkidle' })
  await expect(page.locator('.app-key-input input')).toHaveValue(/^ak_/)
  const hiddenItem = page.locator('.el-form-item').filter({ hasText: '隐藏产品' }).first()
  await hiddenItem.locator('.el-switch').click()
  await Promise.all([
    page.waitForResponse(
      (resp) =>
        resp.url().includes(`/api/v1/admin/products/${productId}`) &&
        resp.request().method() === 'PUT',
    ),
    page.getByRole('button', { name: '保存修改' }).first().click(),
  ])

  // Hidden product disappears from home/list but direct detail remains accessible.
  await page.goto('/', { waitUntil: 'networkidle' })
  await expect(page.getByText('隐藏演示固件')).toHaveCount(0)
  await page.goto('/products', { waitUntil: 'networkidle' })
  await expect(page.getByText('隐藏演示固件')).toHaveCount(0)
  await page.goto('/products/hidden-fw', { waitUntil: 'networkidle' })
  await expect(page.locator('h1')).toHaveText('隐藏演示固件')

  // Admin list shows the hidden tag; archived product can be republished.
  await page.goto('/admin/products', { waitUntil: 'networkidle' })
  const row = page.locator('.el-table__row', { hasText: '隐藏演示固件' }).first()
  await row.waitFor()
  await expect(row).toContainText('隐藏')
  await row.getByRole('button', { name: '归档', exact: true }).click()
  await confirmMessageBox(page)
  await expect(row).toContainText('已归档')
  await row.getByRole('button', { name: '重新发布', exact: true }).click()
  await expect(row).toContainText('已发布')
})
