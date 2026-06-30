import { useEffect, useMemo, useRef, useState } from "react";

import { getCommandCatalog } from "../api";
import type {
  CommandActionDto,
  CommandCatalogDirectiveDto,
  CommandCatalogDto,
  CommandCatalogEntryDto,
  CommandCatalogSubjectDto,
} from "../types";
import { Modal } from "./Modal";

function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Unable to load the command catalog.";
}

function actionLabel(action: CommandActionDto | null): string {
  if (!action) return "NO BINDING";
  switch (action.type) {
    case "key_press":
      return action.key.replace(/_/g, " ").toUpperCase();
    case "key_hold":
      return `${action.key.replace(/_/g, " ").toUpperCase()} · ${action.duration_ms} MS`;
    case "combo":
      return action.keys.map((key) => key.replace(/_/g, " ").toUpperCase()).join(" + ");
    case "system_action":
      return "SYSTEM";
  }
}

function actionSearchText(action: CommandActionDto | null): string {
  if (!action) return "";
  if (action.type === "combo") return action.keys.join(" ");
  if (action.type === "system_action") return action.name;
  return action.key;
}

function normalized(value: string): string {
  return value.toLocaleLowerCase().replace(/ё/g, "е");
}

function subjectText(subject: CommandCatalogSubjectDto): string {
  return [
    subject.id,
    subject.title,
    subject.description ?? "",
    ...subject.phrases,
    actionSearchText(subject.action),
  ].join(" ");
}

function directiveText(directive: CommandCatalogDirectiveDto): string {
  return [
    directive.id,
    directive.title,
    directive.description ?? "",
    ...directive.phrases,
    actionSearchText(directive.action),
  ].join(" ");
}

function entryText(entry: CommandCatalogEntryDto): string {
  const base = [entry.id, entry.title, entry.description ?? ""];
  switch (entry.kind) {
    case "leaf":
      return [...base, ...entry.phrases, actionSearchText(entry.action)].join(" ");
    case "sequence":
    case "one_of":
      return [...base, ...entry.children.map(entryText)].join(" ");
    case "subject_directive":
      return [
        ...base,
        ...entry.subjects.map(subjectText),
        ...entry.directives.map(directiveText),
      ].join(" ");
  }
}

function entryMatches(entry: CommandCatalogEntryDto, query: string): boolean {
  return !query || normalized(entryText(entry)).includes(query);
}

function countCommands(entry: CommandCatalogEntryDto): number {
  switch (entry.kind) {
    case "leaf":
      return 1;
    case "sequence":
    case "one_of":
      return entry.children.reduce((sum, child) => sum + countCommands(child), 0);
    case "subject_directive":
      return entry.directives.length;
  }
}

function ActionBadge({ action }: { action: CommandActionDto | null }) {
  return <span className="command-action-badge">{actionLabel(action)}</span>;
}

function PhraseList({ phrases, query }: { phrases: string[]; query: string }) {
  const matchingPhrase = query
    ? phrases.find((phrase) => normalized(phrase).includes(query))
    : undefined;
  const visible = phrases.slice(0, 3);
  if (matchingPhrase && !visible.includes(matchingPhrase)) visible.push(matchingPhrase);
  const hidden = phrases.filter((phrase) => !visible.includes(phrase));

  return (
    <div className="command-phrases">
      <div className="command-phrase-list" aria-label="Primary voice phrases">
        {visible.map((phrase) => (
          <code key={phrase} className="command-phrase">
            {phrase}
          </code>
        ))}
      </div>
      {hidden.length > 0 && (
        <details className="command-phrase-details">
          <summary>{hidden.length} MORE PHRASES</summary>
          <div className="command-phrase-list">
            {hidden.map((phrase) => (
              <code key={phrase} className="command-phrase">
                {phrase}
              </code>
            ))}
          </div>
        </details>
      )}
    </div>
  );
}

function EntryHeading({
  id,
  title,
  description,
  action,
}: {
  id: string;
  title: string;
  description: string | null;
  action?: CommandActionDto | null;
}) {
  return (
    <header className="command-entry-head">
      <div>
        <h4>{title}</h4>
        <span className="command-entry-id">{id}</span>
      </div>
      {action !== undefined && <ActionBadge action={action} />}
      {description && <p>{description}</p>}
    </header>
  );
}

function CompositeEntry({
  entry,
  query,
  nested = false,
}: {
  entry: Extract<CommandCatalogEntryDto, { kind: "sequence" | "one_of" }>;
  query: string;
  nested?: boolean;
}) {
  const separator = entry.kind === "sequence" ? "THEN" : "OR";
  return (
    <article className={`command-entry command-entry--composite${nested ? " is-nested" : ""}`}>
      <EntryHeading id={entry.id} title={entry.title} description={entry.description} />
      <div className="command-composite" aria-label={`${entry.title} command structure`}>
        {entry.children.map((child, index) => (
          <div className="command-composite-part" key={child.id}>
            {index > 0 && <span className="command-composite-separator">{separator}</span>}
            <CommandEntry entry={child} query={query} nested />
          </div>
        ))}
      </div>
    </article>
  );
}

function SubjectDirectiveEntry({
  entry,
  query,
  nested = false,
}: {
  entry: Extract<CommandCatalogEntryDto, { kind: "subject_directive" }>;
  query: string;
  nested?: boolean;
}) {
  return (
    <article className={`command-entry command-entry--orders${nested ? " is-nested" : ""}`}>
      <EntryHeading id={entry.id} title={entry.title} description={entry.description} />
      <div className="command-rule-line">
        <span>ADDRESS</span>
        <b>→</b>
        <span>DIRECTIVE</span>
        <small>UP TO {entry.max_subjects}</small>
      </div>
      <section className="command-subjects" aria-labelledby={`${entry.id}-subjects`}>
        <h5 id={`${entry.id}-subjects`}>AVAILABLE ADDRESSEES</h5>
        <div className="command-subject-grid">
          {entry.subjects.map((subject) => (
            <div className="command-subject" key={subject.id}>
              <div className="command-subject-title">
                <strong>{subject.title}</strong>
                <ActionBadge action={subject.action} />
              </div>
              {subject.description && <p>{subject.description}</p>}
              <PhraseList phrases={subject.phrases} query={query} />
            </div>
          ))}
        </div>
      </section>
      <section className="command-directives" aria-labelledby={`${entry.id}-directives`}>
        <h5 id={`${entry.id}-directives`}>DIRECTIVES</h5>
        {entry.directives.map((directive) => (
          <article className="command-directive" key={directive.id}>
            <EntryHeading
              id={directive.id}
              title={directive.title}
              description={directive.description}
              action={directive.action}
            />
            <div className="command-action-chain" aria-label="Key sequence">
              <span>ADDRESSEE KEY</span>
              <b>→</b>
              <ActionBadge action={directive.action} />
            </div>
            <PhraseList phrases={directive.phrases} query={query} />
          </article>
        ))}
      </section>
    </article>
  );
}

function CommandEntry({
  entry,
  query,
  nested = false,
}: {
  entry: CommandCatalogEntryDto;
  query: string;
  nested?: boolean;
}) {
  if (entry.kind === "sequence" || entry.kind === "one_of") {
    return <CompositeEntry entry={entry} query={query} nested={nested} />;
  }
  if (entry.kind === "subject_directive") {
    return <SubjectDirectiveEntry entry={entry} query={query} nested={nested} />;
  }
  return (
    <article className={`command-entry command-entry--leaf${nested ? " is-nested" : ""}`}>
      <EntryHeading
        id={entry.id}
        title={entry.title}
        description={entry.description}
        action={entry.action}
      />
      <PhraseList phrases={entry.phrases} query={query} />
    </article>
  );
}

export function CommandReferenceModal({ onClose }: { onClose: () => void }) {
  const searchRef = useRef<HTMLInputElement>(null);
  const [catalog, setCatalog] = useState<CommandCatalogDto | null>(null);
  const [query, setQuery] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [requestId, setRequestId] = useState(0);

  useEffect(() => {
    let active = true;
    setCatalog(null);
    setError(null);
    getCommandCatalog()
      .then((value) => {
        if (active) setCatalog(value);
      })
      .catch((reason) => {
        if (active) setError(errorMessage(reason));
      });
    return () => {
      active = false;
    };
  }, [requestId]);

  const normalizedQuery = normalized(query.trim());
  const filteredGroups = useMemo(
    () =>
      (catalog?.groups ?? [])
        .map((group) => ({
          ...group,
          entries: group.entries.filter((entry) => entryMatches(entry, normalizedQuery)),
        }))
        .filter((group) => group.entries.length > 0),
    [catalog, normalizedQuery],
  );
  const commandCount = filteredGroups.reduce(
    (sum, group) =>
      sum + group.entries.reduce((groupSum, entry) => groupSum + countCommands(entry), 0),
    0,
  );

  const footer = (
    <>
      <span className="command-reference-count" role="status">
        {catalog
          ? `${commandCount} COMMANDS`
          : error
            ? "COMMANDS UNAVAILABLE"
            : "LOADING COMMANDS"}
      </span>
      <button className="btn-physical btn-stop" type="button" onClick={onClose}>
        CLOSE
      </button>
    </>
  );

  return (
    <Modal
      title="COMMAND REFERENCE"
      subtitle={catalog?.profile_title ?? "Active command profile"}
      onClose={onClose}
      footer={footer}
      initialFocusRef={searchRef}
    >
      <div className="command-reference">
        <div className="command-search-bar">
          <label htmlFor="command-reference-search">SEARCH COMMANDS &amp; PHRASES</label>
          <div className="command-search-control">
            <input
              id="command-reference-search"
              className="adv-text"
              type="search"
              autoComplete="off"
              placeholder="Название, фраза или клавиша"
              ref={searchRef}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
            />
            {query && (
              <button className="btn-physical" type="button" onClick={() => setQuery("")}>
                CLEAR
              </button>
            )}
          </div>
        </div>

        {!catalog && !error && <div className="command-reference-state">LOADING PROFILE…</div>}
        {error && (
          <div className="command-reference-state command-reference-state--error" role="alert">
            <p>{error}</p>
            <button className="btn-physical btn-amber" type="button" onClick={() => setRequestId((id) => id + 1)}>
              RETRY
            </button>
          </div>
        )}
        {catalog && filteredGroups.length === 0 && (
          <div className="command-reference-state">NO COMMANDS MATCH “{query}”</div>
        )}
        {filteredGroups.map((group) => (
          <section className="command-group" key={group.id}>
            <h3>{group.title}</h3>
            <div className="command-group-entries">
              {group.entries.map((entry) => (
                <CommandEntry key={entry.id} entry={entry} query={normalizedQuery} />
              ))}
            </div>
          </section>
        ))}
      </div>
    </Modal>
  );
}
