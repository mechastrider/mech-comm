import { useEffect, useMemo, useRef, useState } from "react";
import { getCommandCatalog } from "../api";
import { useI18n } from "../i18n";
import type { CommandCatalogDto } from "../types";
import { catalogItems, normalized } from "./command-reference/catalog";
import { CommandDetails } from "./command-reference/CommandDetails";

export function CommandReferenceScreen({ active, profileId, onBack }: {
  active: boolean;
  profileId: string;
  onBack: () => void;
}) {
  const { t } = useI18n();
  const [catalog, setCatalog] = useState<CommandCatalogDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [query, setQuery] = useState("");
  const [groupId, setGroupId] = useState<string | null>(null);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [detailOpen, setDetailOpen] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const detailRef = useRef<HTMLElement>(null);
  const lastRowRef = useRef<HTMLButtonElement | null>(null);
  const scroll = useRef({ list: 0, detail: 0 });

  useEffect(() => {
    if (!active || catalog) return;
    let cancelled = false;
    setError(null);
    getCommandCatalog().then(value => {
      if (!cancelled) {
        if (value.profile_id !== profileId) {
          setError(t.ref_load_error);
        } else {
          setCatalog(value);
        }
      }
    }).catch(reason => {
      if (!cancelled) setError(reason instanceof Error ? reason.message : typeof reason === "string" ? reason : t.ref_load_error);
    });
    return () => { cancelled = true; };
  }, [active, profileId, attempt, catalog, t.ref_load_error]);

  useEffect(() => {
    if (!active) return;
    searchRef.current?.focus({ preventScroll: true });
    if (listRef.current) listRef.current.scrollTop = scroll.current.list;
    if (detailRef.current) detailRef.current.scrollTop = scroll.current.detail;
  }, [active]);

  const items = useMemo(() => catalog ? catalogItems(catalog) : [], [catalog]);
  const needle = normalized(query.trim());
  const selectedGroup = catalog?.groups.find(group => group.id === groupId) ?? catalog?.groups[0];
  const visible = useMemo(() => items.filter(item => needle
    ? item.searchText.includes(needle)
    : item.groupId === selectedGroup?.id), [items, needle, selectedGroup?.id]);
  const selected = visible.find(item => item.key === selectedKey) ?? visible[0];
  const resetScroll = () => {
    scroll.current = { list: 0, detail: 0 };
    if (listRef.current) listRef.current.scrollTop = 0;
    if (detailRef.current) detailRef.current.scrollTop = 0;
  };
  const updateQuery = (value: string) => {
    setQuery(value);
    setDetailOpen(false);
    resetScroll();
  };

  return (
    <main id="command-reference" className="reference-screen" hidden={!active} tabIndex={-1} aria-labelledby="reference-title">
      <header className="reference-header">
        <button type="button" className="btn-physical reference-back" onClick={onBack}>← {t.ref_back}</button>
        <div><h1 id="reference-title">{t.ref_title}</h1><p>{catalog?.profile_title ?? t.ref_subtitle_fallback}</p></div>
      </header>
      <div className="reference-toolbar">
        <label htmlFor="reference-search">{t.ref_search_label}</label>
        <div className="reference-search-control">
          <input id="reference-search" ref={searchRef} type="search" autoComplete="off"
            placeholder={t.ref_search_placeholder} value={query} onChange={event => updateQuery(event.target.value)} />
          {query && <button type="button" className="btn-physical" onClick={() => { updateQuery(""); searchRef.current?.focus(); }}>{t.ref_clear}</button>}
        </div>
        <span className="reference-count" role="status">{catalog ? t.ref_count(visible.length) : error ? t.ref_unavailable : t.ref_loading_count}</span>
      </div>
      {!catalog ? (
        <div className="reference-state" role={error ? "alert" : "status"}>
          <p>{error ?? t.ref_loading}</p>
          {error && <button type="button" className="btn-physical" onClick={() => setAttempt(value => value + 1)}>{t.ref_retry}</button>}
        </div>
      ) : (
        <div className="reference-workspace" data-detail={detailOpen || undefined}>
          <nav className="reference-groups" aria-label={t.ref_sections}>
            <h2>{t.ref_sections}</h2>
            {catalog.groups.map(group => (
              <button type="button" key={group.id} aria-pressed={!needle && selectedGroup?.id === group.id}
                onClick={() => { setGroupId(group.id); setSelectedKey(null); updateQuery(""); }}>
                <span>{group.title}</span><small>{items.filter(item => item.groupId === group.id).length}</small>
              </button>
            ))}
            <p className="reference-guide">{t.ref_guide}</p>
          </nav>
          <div className="reference-list" ref={listRef} onScroll={event => { if (active && event.currentTarget.clientHeight) scroll.current.list = event.currentTarget.scrollTop; }}>
            <h2>{needle ? t.ref_results : selectedGroup?.title ?? t.ref_sections}</h2>
            {visible.map(item => (
              <button type="button" key={item.key} className="reference-row" aria-current={selected?.key === item.key ? "true" : undefined}
                onClick={event => {
                  lastRowRef.current = event.currentTarget;
                  if (selected?.key !== item.key && detailRef.current) { detailRef.current.scrollTop = 0; scroll.current.detail = 0; }
                  setSelectedKey(item.key); setDetailOpen(true);
                  if (window.matchMedia("(max-width: 640px)").matches) requestAnimationFrame(() => detailRef.current?.focus({ preventScroll: true }));
                }}>
                <span><strong>{item.title}</strong><small>{needle ? item.groupTitle : item.directive ? t.ref_order_pattern : item.entry.kind === "leaf" ? item.entry.phrases[0] : t.ref_composite}{item.modName && <> · <span className="reference-list-mod">{item.modName}</span></>}</small></span>
                <span aria-hidden="true">›</span>
              </button>
            ))}
            {!visible.length && <div className="reference-empty"><p>{needle ? t.ref_no_match(query) : t.ref_empty}</p>{needle && <button className="btn-physical" type="button" onClick={() => updateQuery("")}>{t.ref_clear}</button>}</div>}
          </div>
          <section className="reference-detail" ref={detailRef} tabIndex={-1} aria-label={t.ref_details}
            onScroll={event => { if (active && event.currentTarget.clientHeight) scroll.current.detail = event.currentTarget.scrollTop; }}>
            <button type="button" className="btn-physical reference-to-list" onClick={() => { setDetailOpen(false); requestAnimationFrame(() => lastRowRef.current?.focus({ preventScroll: true })); }}>← {t.ref_to_list}</button>
            {selected ? <CommandDetails key={selected.key} item={selected} query={needle} /> : <p>{t.ref_choose_command}</p>}
          </section>
        </div>
      )}
      <footer className="reference-footer">{t.ref_read_only}</footer>
    </main>
  );
}
