// Lightweight in-repo i18n: typed dictionaries, no runtime deps.
// `Dict` is derived from the English dictionary; `ru` (and any future
// language) must satisfy it, so `tsc` enforces key parity at build time.
// Adding a language = one dictionary file + one entry in DICTS/LangCode.
import { createContext, useContext, type ReactNode } from "react";

import { en } from "./en";
import { ru } from "./ru";

export type Dict = typeof en;
export type LangCode = "en" | "ru";

export const LANGUAGES: { code: LangCode; label: string }[] = [
  { code: "en", label: "EN" },
  { code: "ru", label: "RU" },
];

const DICTS: Record<LangCode, Dict> = { en, ru };

export function normalizeLang(value: unknown): LangCode {
  return value === "en" ? "en" : "ru";
}

interface I18n {
  t: Dict;
  lang: LangCode;
}

const I18nContext = createContext<I18n>({ t: en, lang: "en" });

export function I18nProvider({
  lang,
  children,
}: {
  lang: LangCode;
  children: ReactNode;
}) {
  return (
    <I18nContext.Provider value={{ t: DICTS[lang], lang }}>
      {children}
    </I18nContext.Provider>
  );
}

export function useI18n(): I18n {
  return useContext(I18nContext);
}
