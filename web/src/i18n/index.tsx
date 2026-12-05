import { createContext, useContext, useState, type ReactNode } from "react";
import vi from "./vi.json";
import en from "./en.json";

export type Lang = "vi" | "en";
type Dict = Record<string, string>;
const dicts: Record<Lang, Dict> = { vi, en };

type Ctx = { lang: Lang; setLang: (l: Lang) => void; t: (key: string, vars?: Record<string, string>) => string };

function translate(lang: Lang, key: string, vars?: Record<string, string>) {
  let s = dicts[lang][key] ?? dicts.vi[key] ?? key;
  for (const [k, v] of Object.entries(vars ?? {})) s = s.replace(`{${k}}`, v);
  return s;
}

const I18n = createContext<Ctx>({ lang: "vi", setLang: () => {}, t: (k, v) => translate("vi", k, v) });

export function I18nProvider({ children }: { children: ReactNode }) {
  const [lang, setLangState] = useState<Lang>(() => (localStorage.getItem("lang") as Lang) || "vi");
  const setLang = (l: Lang) => {
    localStorage.setItem("lang", l);
    setLangState(l);
  };
  return <I18n.Provider value={{ lang, setLang, t: (k, v) => translate(lang, k, v) }}>{children}</I18n.Provider>;
}

export const useT = () => useContext(I18n);
