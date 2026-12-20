import { describe, expect, it } from 'vitest'
import {
  buildCategoryTree,
  categorySubtreeIds,
  flattenCategoryTree,
  type CategoryInput,
} from '../utils/category'

const categories: CategoryInput[] = [
  { id: 'tools', name: '工具', parent_id: null, sort_order: 2 },
  { id: 'firmware', name: '固件', parent_id: null, sort_order: 1 },
  { id: 'debug', name: '调试工具', parent_id: 'tools', sort_order: 2 },
  { id: 'flash', name: '刷机工具', parent_id: 'tools', sort_order: 1 },
  { id: 'serial', name: '串口工具', parent_id: 'debug', sort_order: 1 },
  { id: 'orphan', name: '孤立分类', parent_id: 'missing', sort_order: 3 },
  { id: 'self', name: '自引用', parent_id: 'self', sort_order: 4 },
]

describe('category tree utils', () => {
  it('builds unlimited-depth trees, sorts siblings and treats orphans as roots', () => {
    const tree = buildCategoryTree(categories)
    expect(tree.map((node) => node.id)).toEqual(['firmware', 'tools', 'orphan', 'self'])
    const tools = tree.find((node) => node.id === 'tools')
    expect(tools?.children.map((node) => node.id)).toEqual(['flash', 'debug'])
    expect(tools?.children[1]?.children.map((node) => node.id)).toEqual(['serial'])
  })

  it('flattens categories depth-first with depth metadata', () => {
    const flat = flattenCategoryTree(categories)
    expect(flat.map(({ category, depth }) => [category.id, depth])).toEqual([
      ['firmware', 0],
      ['tools', 0],
      ['flash', 1],
      ['debug', 1],
      ['serial', 2],
      ['orphan', 0],
      ['self', 0],
    ])
  })

  it('collects root and descendant ids for parent option filtering', () => {
    const subtree = categorySubtreeIds(categories, 'tools')
    expect([...subtree].sort()).toEqual(['debug', 'flash', 'serial', 'tools'])
    expect([...categorySubtreeIds(categories, 'firmware')]).toEqual(['firmware'])
  })
})
