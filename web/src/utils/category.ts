export interface CategoryInput {
  id: string
  name: string
  parent_id?: string | null
  sort_order?: number
}

export type CategoryTreeNode<T extends CategoryInput> = T & {
  children: CategoryTreeNode<T>[]
}

export interface FlatCategory<T extends CategoryInput> {
  category: T
  depth: number
}

function compareCategories(left: CategoryInput, right: CategoryInput): number {
  const orderDiff = (left.sort_order ?? 0) - (right.sort_order ?? 0)
  if (orderDiff !== 0) return orderDiff
  return left.name.localeCompare(right.name, 'zh-CN')
}

/**
 * Builds an unlimited-depth category tree from a flat list.
 * Items with missing or self-referencing parents become roots.
 */
export function buildCategoryTree<T extends CategoryInput>(
  items: T[],
): CategoryTreeNode<T>[] {
  const nodes = new Map<string, CategoryTreeNode<T>>()
  for (const item of items) {
    nodes.set(item.id, { ...item, children: [] })
  }
  const roots: CategoryTreeNode<T>[] = []
  for (const item of items) {
    const node = nodes.get(item.id)
    if (!node) continue
    const parentId = item.parent_id
    const parent = parentId && parentId !== item.id ? nodes.get(parentId) : undefined
    if (parent) {
      parent.children.push(node)
    } else {
      roots.push(node)
    }
  }
  const sortNodes = (list: CategoryTreeNode<T>[]): void => {
    list.sort(compareCategories)
    for (const node of list) sortNodes(node.children)
  }
  sortNodes(roots)
  return roots
}

/** Depth-first flattened list for select options and indented menus. */
export function flattenCategoryTree<T extends CategoryInput>(
  items: T[],
): FlatCategory<T>[] {
  const result: FlatCategory<T>[] = []
  const visit = (nodes: CategoryTreeNode<T>[], depth: number): void => {
    for (const node of nodes) {
      result.push({ category: node, depth })
      visit(node.children, depth + 1)
    }
  }
  visit(buildCategoryTree(items), 0)
  return result
}

/** Returns the id itself plus all descendant ids (cycle-safe). */
export function categorySubtreeIds<T extends CategoryInput>(
  items: T[],
  rootId: string,
): Set<string> {
  const childrenByParent = new Map<string, T[]>()
  for (const item of items) {
    if (!item.parent_id || item.parent_id === item.id) continue
    const siblings = childrenByParent.get(item.parent_id) ?? []
    siblings.push(item)
    childrenByParent.set(item.parent_id, siblings)
  }
  const result = new Set<string>()
  const queue = [rootId]
  while (queue.length) {
    const current = queue.shift() as string
    if (result.has(current)) continue
    result.add(current)
    for (const child of childrenByParent.get(current) ?? []) {
      queue.push(child.id)
    }
  }
  return result
}
