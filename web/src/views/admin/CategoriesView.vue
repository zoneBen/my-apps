<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import {
  ElButton,
  ElDialog,
  ElForm,
  ElFormItem,
  ElInput,
  ElInputNumber,
  ElMessage,
  ElMessageBox,
  ElOption,
  ElSelect,
  ElTable,
  ElTableColumn,
} from 'element-plus'
import {
  createCategory,
  deleteCategory,
  listCategories,
  updateCategory,
  type Category,
} from '../../api/admin'
import { getErrorMessage } from '../../api/http'
import {
  buildCategoryTree,
  categorySubtreeIds,
  flattenCategoryTree,
} from '../../utils/category'

const SLUG_PATTERN = /^[a-z0-9][a-z0-9-]{1,62}$/

const categories = ref<Category[]>([])
const loading = ref(false)
const saving = ref(false)
const errorText = ref('')
const dialogVisible = ref(false)
const editingId = ref<string | null>(null)
const formError = ref('')
const form = reactive({
  name: '',
  slug: '',
  sortOrder: 0,
  parentId: '',
})

const count = computed(() => categories.value.length)
const categoryTree = computed(() => buildCategoryTree(categories.value))
const parentOptions = computed(() => {
  const excluded = editingId.value
    ? categorySubtreeIds(categories.value, editingId.value)
    : new Set<string>()
  return flattenCategoryTree(categories.value).filter(
    ({ category }) => !excluded.has(category.id),
  )
})

function resetForm(): void {
  form.name = ''
  form.slug = ''
  form.sortOrder = 0
  form.parentId = ''
  formError.value = ''
}

watch(
  [() => form.name, () => form.slug],
  () => {
    if (formError.value) formError.value = ''
  },
)

async function load(): Promise<void> {
  loading.value = true
  errorText.value = ''
  try {
    categories.value = await listCategories()
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  void load()
})

function openCreate(): void {
  editingId.value = null
  resetForm()
  dialogVisible.value = true
}

function openEdit(category: Category): void {
  editingId.value = category.id
  resetForm()
  form.name = category.name
  form.slug = category.slug
  form.sortOrder = category.sort_order
  form.parentId = category.parent_id ?? ''
  dialogVisible.value = true
}

function validate(): string {
  const name = form.name.trim()
  if (!name) return '请输入分类名称'
  if (name.length > 80) return '分类名称不能超过 80 个字符'
  const slug = form.slug.trim()
  if (!SLUG_PATTERN.test(slug)) {
    return 'Slug 需为 2-63 位小写字母、数字或连字符，并以字母或数字开头'
  }
  if (!Number.isInteger(form.sortOrder)) return '排序值必须是整数'
  return ''
}

async function save(): Promise<void> {
  if (saving.value) return
  const validation = validate()
  if (validation) {
    formError.value = validation
    return
  }
  saving.value = true
  formError.value = ''
  const payload = {
    slug: form.slug.trim(),
    name: form.name.trim(),
    sort_order: form.sortOrder,
    parent_id: form.parentId || null,
  }
  try {
    if (editingId.value) {
      await updateCategory(editingId.value, payload)
      ElMessage.success('分类已更新')
    } else {
      await createCategory(payload)
      ElMessage.success('分类已创建')
    }
    dialogVisible.value = false
    await load()
  } catch (error: unknown) {
    formError.value = getErrorMessage(error)
  } finally {
    saving.value = false
  }
}

async function removeCategory(category: Category): Promise<void> {
  try {
    await ElMessageBox.confirm(
      `确定删除分类「${category.name}」吗？其子分类将变为顶级分类，关联产品将保留并变为未分类。`,
      '删除分类',
      { type: 'warning', confirmButtonText: '删除', cancelButtonText: '取消' },
    )
  } catch {
    return
  }
  try {
    await deleteCategory(category.id)
    ElMessage.success('分类已删除')
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}
</script>

<template>
  <div class="categories-page">
    <div class="toolbar">
      <span class="toolbar__desc">
        树形分类支持无限层级嵌套；点击行首箭头展开/折叠，删除分类后子分类变为顶级分类、关联产品变为未分类。
      </span>
      <div style="flex: 1" />
      <span class="toolbar__count">共 {{ count }} 个分类</span>
      <ElButton @click="load">刷新</ElButton>
      <ElButton type="primary" @click="openCreate">新建分类</ElButton>
    </div>

    <div v-if="errorText" class="category-error">
      <span class="error-text">{{ errorText }}</span>
      <ElButton size="small" link type="primary" @click="load">重新加载</ElButton>
    </div>

    <ElTable
      v-loading="loading"
      :data="categoryTree"
      row-key="id"
      default-expand-all
      :tree-props="{ children: 'children' }"
      border
      stripe
      empty-text="暂无分类，点击右上角「新建分类」创建第一个分类"
    >
      <ElTableColumn label="分类" min-width="240">
        <template #default="{ row }">
          <div class="category-cell">
            <span class="category-cell__icon" aria-hidden="true">
              <svg viewBox="0 0 20 20" fill="none">
                <path
                  d="M2.5 6.2A1.7 1.7 0 0 1 4.2 4.5h3l1.6 1.8h7A1.7 1.7 0 0 1 17.5 8v6.3a1.7 1.7 0 0 1-1.7 1.7H4.2a1.7 1.7 0 0 1-1.7-1.7V6.2Z"
                  stroke="currentColor"
                  stroke-width="1.3"
                  stroke-linejoin="round"
                />
              </svg>
            </span>
            <div>
              <strong>{{ row.name }}</strong>
              <div class="muted category-cell__sub">
                ID · {{ String(row.id).slice(0, 8) }}…
              </div>
            </div>
          </div>
        </template>
      </ElTableColumn>
      <ElTableColumn label="Slug" min-width="180">
        <template #default="{ row }">
          <code class="slug-pill">{{ row.slug }}</code>
        </template>
      </ElTableColumn>
      <ElTableColumn label="排序" width="120" align="center">
        <template #default="{ row }">
          <span class="sort-value">{{ row.sort_order }}</span>
        </template>
      </ElTableColumn>
      <ElTableColumn label="操作" width="160" fixed="right">
        <template #default="{ row }">
          <ElButton size="small" link type="primary" @click="openEdit(row as Category)">
            编辑
          </ElButton>
          <ElButton size="small" link type="danger" @click="removeCategory(row as Category)">
            删除
          </ElButton>
        </template>
      </ElTableColumn>
    </ElTable>

    <ElDialog
      v-model="dialogVisible"
      :title="editingId ? '编辑分类' : '新建分类'"
      width="480px"
      @closed="formError = ''"
    >
      <ElForm label-position="top" @submit.prevent>
        <ElFormItem label="分类名称" required>
          <ElInput
            v-model="form.name"
            maxlength="80"
            placeholder="如：工具链"
            @keyup.enter="save"
          />
        </ElFormItem>
        <ElFormItem label="Slug" required>
          <ElInput
            v-model="form.slug"
            maxlength="63"
            placeholder="如：tools"
            @keyup.enter="save"
          />
          <p class="form-hint">
            用于公开站点筛选链接，2-63 位小写字母、数字或连字符，且以字母或数字开头。
          </p>
        </ElFormItem>
        <ElFormItem label="上级分类">
          <ElSelect
            v-model="form.parentId"
            clearable
            filterable
            placeholder="顶级分类（无上级）"
            style="width: 100%"
          >
            <ElOption
              v-for="option in parentOptions"
              :key="option.category.id"
              :label="`${'\u3000'.repeat(option.depth)}${option.category.name}`"
              :value="option.category.id"
            />
          </ElSelect>
          <p class="form-hint">不选择则作为顶级分类；支持任意层级嵌套，不能选择自身或其子分类。</p>
        </ElFormItem>
        <ElFormItem label="排序值">
          <ElInputNumber
            v-model="form.sortOrder"
            :min="-9999"
            :max="9999"
            :step="1"
            :precision="0"
            style="width: 100%"
          />
          <p class="form-hint">同级中数值越小越靠前，相同时按分类名称排序。</p>
        </ElFormItem>
        <p v-if="formError" class="form-error">{{ formError }}</p>
      </ElForm>
      <template #footer>
        <ElButton @click="dialogVisible = false">取消</ElButton>
        <ElButton type="primary" :loading="saving" @click="save">
          {{ editingId ? '保存' : '创建' }}
        </ElButton>
      </template>
    </ElDialog>
  </div>
</template>

<style scoped>
.categories-page {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.toolbar__count {
  padding: 4px 11px;
  border-radius: 999px;
  border: 1px solid rgba(96, 165, 250, 0.2);
  font-family: var(--font-mono);
  font-size: 11px;
  color: #9db8dd;
  background: rgba(8, 18, 42, 0.55);
  white-space: nowrap;
}

.category-error {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 14px;
  border-radius: 12px;
  border: 1px solid rgba(251, 113, 133, 0.28);
  background: rgba(251, 113, 133, 0.08);
}

.category-cell {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  vertical-align: middle;
}

.category-cell__icon {
  width: 32px;
  height: 32px;
  border-radius: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: #22d3ee;
  background: linear-gradient(150deg, rgba(34, 211, 238, 0.16), rgba(59, 130, 246, 0.08));
  border: 1px solid rgba(34, 211, 238, 0.24);
  flex-shrink: 0;
}

.category-cell__icon svg {
  width: 17px;
  height: 17px;
}

.category-cell__sub {
  font-size: 12px;
}

.slug-pill {
  font-family: var(--font-mono);
  font-size: 12px;
  color: #8eedfa;
  padding: 3px 8px;
  border-radius: 6px;
  background: rgba(34, 211, 238, 0.08);
  border: 1px solid rgba(34, 211, 238, 0.16);
}

.sort-value {
  display: inline-flex;
  min-width: 34px;
  justify-content: center;
  padding: 3px 10px;
  border-radius: 8px;
  font-family: var(--font-mono);
  font-size: 12px;
  color: #c4b5fd;
  background: rgba(139, 92, 246, 0.1);
  border: 1px solid rgba(139, 92, 246, 0.22);
}

.form-hint {
  margin: 6px 0 0;
  font-size: 12px;
  line-height: 1.6;
  color: var(--color-ink-faint);
}

.form-error {
  margin: 0;
  padding: 8px 12px;
  border-radius: 10px;
  border: 1px solid rgba(251, 113, 133, 0.3);
  background: rgba(251, 113, 133, 0.08);
  color: var(--color-danger);
  font-size: 13px;
  line-height: 1.6;
}
</style>
