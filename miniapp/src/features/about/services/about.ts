import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import { COMPANY_PROFILE_PATH } from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'

/** GET /api/v1/erp/company-profile 出参（CompanyProfilePublic）逐字段对齐。 */
export const companyProfileSchema = z.strictObject({
  name: z.string(),
  short_name: z.string().nullable(),
  logo: z.string().nullable(),
})

export type CompanyProfile = z.infer<typeof companyProfileSchema>

export const aboutService = {
  async load(): Promise<CompanyProfile> {
    const value = await apiClient.get<unknown>(COMPANY_PROFILE_PATH)
    const result = companyProfileSchema.safeParse(value)
    if (!result.success) {
      throw new AppError({
        code: 'INVALID_RESPONSE',
        message: `Invalid company profile response from ${COMPANY_PROFILE_PATH}`,
      })
    }
    return result.data
  },
}
