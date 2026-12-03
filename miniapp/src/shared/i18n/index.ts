import { enUS } from './en-US'
import { zhCN } from './zh-CN'

export type MessageDictionary = {
  [S in keyof typeof zhCN]: {
    [L in keyof (typeof zhCN)[S]]: (typeof zhCN)[S][L] extends string
      ? string
      : { [LL in keyof (typeof zhCN)[S][L]]: string }
  }
}

type MessageSection = keyof MessageDictionary
type MessageLeafOf<S extends MessageSection> = keyof MessageDictionary[S] & string
type MessageChildOf<
  S extends MessageSection,
  L extends MessageLeafOf<S>,
> = MessageDictionary[S][L] extends object ? keyof MessageDictionary[S][L] & string : never

type LeafKey<S extends MessageSection> = {
  [L in MessageLeafOf<S>]:
    | `${S}.${L}`
    | (MessageDictionary[S][L] extends object ? `${S}.${L}.${MessageChildOf<S, L>}` : never)
}[MessageLeafOf<S>]

export type MessageKey = { [S in MessageSection]: LeafKey<S> }[MessageSection]

export type MessageLocale = keyof typeof dictionaries

export const dictionaries = {
  'zh-CN': zhCN,
  'en-US': enUS,
} as const satisfies Record<string, MessageDictionary>

export function createTranslator(locale: MessageLocale) {
  const dictionary: MessageDictionary = dictionaries[locale]

  return function translate(key: MessageKey): string {
    const parts = key.split('.')
    const section = dictionary[parts[0] as MessageSection] as Record<
      string,
      Record<string, string> | string
    >
    const leaf = section[parts[1] as string]
    const value =
      parts[2] !== undefined ? (leaf as Record<string, string>)[parts[2] as string] : leaf
    if (typeof value !== 'string') throw new Error(`Missing message: ${key}`)
    return value
  }
}

export const t = createTranslator('zh-CN')
