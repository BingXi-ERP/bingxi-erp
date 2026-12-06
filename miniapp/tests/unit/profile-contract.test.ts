import { describe, expect, it } from 'vitest'
import { profileSchema } from '../../src/features/profile/types'

/**
 * 资料页 schema 契约：GET /users/me 出参逐字段（UserResponse）。
 * 这里只锁两件会直接导致页面显示错误的事：
 * 1) 合法出参原样通过（字段齐全）；
 * 2) 缺字段或类型不符必须抛错，绝不静默降级成"暂无数据"。
 */
describe('profileSchema contract', () => {
  const valid = {
    id: 7,
    username: 'alice',
    real_name: '张三',
    avatar: null,
    email: null,
    phone: '13800000000',
    role_id: 3,
    department_id: 9,
    is_active: true,
    customer_id: null,
    created_at: '2026-12-05T00:00:00Z',
    department_name: '销售部',
    role_names: ['销售经理'],
  }

  it('accepts a full backend payload', () => {
    const parsed = profileSchema.parse(valid)
    expect(parsed.username).toBe('alice')
    expect(parsed.role_names).toEqual(['销售经理'])
  })

  it('rejects a payload missing required fields', () => {
    const broken: Record<string, unknown> = { ...valid }
    delete broken.department_name
    expect(() => profileSchema.parse(broken)).toThrow()
  })

  it('rejects a payload whose role_names is not an array', () => {
    expect(() => profileSchema.parse({ ...valid, role_names: '销售经理' })).toThrow()
  })
})
