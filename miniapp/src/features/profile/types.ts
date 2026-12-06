import { z } from 'zod'

/**
 * GET /api/v1/erp/users/me 出参（backend/src/handlers/user_handler.rs UserResponse）逐字段对齐。
 * 可空 Rust Option 字段在 JSON 中恒为 null；role_names 来自 LEFT JOIN，单角色命中含一个元素。
 * 该出参不是 /auth/me 的 UserInfo，二者字段集不同，禁止混用同一 schema。
 */
export const profileSchema = z.strictObject({
  id: z.number().int(),
  username: z.string().min(1),
  real_name: z.string().nullable(),
  avatar: z.string().nullable(),
  email: z.string().nullable(),
  phone: z.string().nullable(),
  role_id: z.number().int().nullable(),
  department_id: z.number().int().nullable(),
  is_active: z.boolean(),
  customer_id: z.number().int().nullable(),
  created_at: z.string(),
  department_name: z.string().nullable(),
  role_names: z.array(z.string()),
})

export type Profile = z.infer<typeof profileSchema>

export interface ChangePasswordInput {
  old_password: string
  new_password: string
}

/** PUT /user/profile 入参：仅姓名/邮箱/电话三字段可选，对齐 UpdateCurrentUserProfileRequest。 */
export interface UpdateProfileInput {
  real_name?: string
  email?: string
  phone?: string
}
