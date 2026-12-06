import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import {
  USER_AVATAR_PATH,
  USER_CHANGE_PASSWORD_PATH,
  USER_ME_PATH,
  USER_PROFILE_PATH,
} from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'
import {
  profileSchema,
  type ChangePasswordInput,
  type Profile,
  type UpdateProfileInput,
} from '../types'

const changePasswordResultSchema = z.strictObject({
  success: z.literal(true),
  message: z.string(),
})

const avatarResultSchema = z.strictObject({ avatar_url: z.string().min(1) })

function parse<T>(schema: z.ZodType<T>, value: unknown, path: string): T {
  const result = schema.safeParse(value)
  if (!result.success) {
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({
      code: 'INVALID_RESPONSE',
      message: `Invalid profile response from ${path}: ${fields}`,
    })
  }
  return result.data
}

export const profileService = {
  async me(): Promise<Profile> {
    const value = await apiClient.get<unknown>(USER_ME_PATH)
    return parse(profileSchema, value, USER_ME_PATH)
  },

  async changePassword(input: ChangePasswordInput): Promise<void> {
    const value = await apiClient.post<unknown>(USER_CHANGE_PASSWORD_PATH, input)
    parse(changePasswordResultSchema, value, USER_CHANGE_PASSWORD_PATH)
  },

  /** PUT /user/profile：自助更新当前用户姓名/邮箱/电话（PUT /users/{id} 需 admin，不可用于本人）。 */
  async updateProfile(input: UpdateProfileInput): Promise<Profile> {
    const value = await apiClient.put<unknown>(USER_PROFILE_PATH, input)
    return parse(profileSchema, value, USER_PROFILE_PATH)
  },

  /** 头像走 multipart 上传：文件字段名固定为 avatar，与后端 upload_avatar 读取的字段一致。 */
  async uploadAvatar(filePath: string): Promise<string> {
    const url = await new Promise<string>((resolve, reject) => {
      uni.uploadFile({
        url: USER_AVATAR_PATH,
        filePath,
        name: 'avatar',
        withCredentials: true,
        success: (res) => {
          let payload: unknown
          try {
            payload = JSON.parse(res.data)
          } catch (error) {
            reject(
              new AppError({
                code: 'INVALID_RESPONSE',
                message: `Avatar upload returned non-JSON body: ${String(error)}`,
                httpStatus: res.statusCode,
              }),
            )
            return
          }
          if (res.statusCode < 200 || res.statusCode >= 300) {
            reject(
              new AppError({
                code: 'UPLOAD_FAILED',
                message: 'Avatar upload failed',
                httpStatus: res.statusCode,
              }),
            )
            return
          }
          try {
            resolve(parse(avatarResultSchema, unwrapEnvelope(payload), USER_AVATAR_PATH).avatar_url)
          } catch (error) {
            reject(error)
          }
        },
        fail: (error) => {
          reject(
            new AppError({
              code: 'NETWORK_ERROR',
              message: error.errMsg.length > 0 ? error.errMsg : 'Avatar upload network error',
            }),
          )
        },
      })
    })
    return url
  },
}

/** 上传接口同样返回统一信封 { code, data }，这里只剥壳，畸形信封交给 parse 报错。 */
function unwrapEnvelope(raw: unknown): unknown {
  if (typeof raw === 'object' && raw !== null && 'data' in raw) {
    return (raw as { data: unknown }).data
  }
  return raw
}
