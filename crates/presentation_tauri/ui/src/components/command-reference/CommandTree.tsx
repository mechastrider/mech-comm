import { useI18n } from "../../i18n";
import type { CommandActionDto, CommandCatalogEntryDto } from "../../types";
import { actionLabel, normalized } from "./catalog";

export function ActionBadge({ action }: { action: CommandActionDto | null }) {
  const { t } = useI18n();
  return <span className="command-action-badge">{actionLabel(action, t)}</span>;
}

export function PhraseList({ phrases, query }: { phrases: string[]; query: string }) {
  const { t } = useI18n();
  const matchingPhrase = query
    ? phrases.find((phrase) => normalized(phrase).includes(query))
    : undefined;
  const visible = phrases.slice(0, 3);
  if (matchingPhrase && !visible.includes(matchingPhrase)) visible.push(matchingPhrase);
  const hidden = phrases.filter((phrase) => !visible.includes(phrase));

  return (
    <div className="command-phrases">
      <div className="command-phrase-list" aria-label={t.ref_phrases_aria}>
        {visible.map((phrase) => (
          <code key={phrase} className="command-phrase">
            {phrase}
          </code>
        ))}
      </div>
      {hidden.length > 0 && (
        <details className="command-phrase-details">
          <summary>{t.ref_more_phrases(hidden.length)}</summary>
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
  modName,
  action,
}: {
  id: string;
  title: string;
  description: string | null;
  modName?: string | null;
  action?: CommandActionDto | null;
}) {
  const { t } = useI18n();
  return (
    <header className="command-entry-head">
      <div>
        <h4>{title}</h4>
        {modName && <small className="reference-mod">{t.ref_mod} · {modName}</small>}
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
  const { t } = useI18n();
  const separator = entry.kind === "sequence" ? t.ref_then : t.ref_or;
  return (
    <article className={`command-entry command-entry--composite${nested ? " is-nested" : ""}`}>
      <EntryHeading id={entry.id} title={entry.title} description={entry.description} modName={nested ? entry.mod_name : null} />
      <div className="command-composite" aria-label={t.ref_structure_aria(entry.title)}>
        {entry.children.map((child, index) => (
          <div className="command-composite-part" key={child.id}>
            {index > 0 && <span className="command-composite-separator">{separator}</span>}
            <CommandTree entry={child} query={query} nested />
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
  const { t } = useI18n();
  return (
    <article className={`command-entry command-entry--orders${nested ? " is-nested" : ""}`}>
      <EntryHeading id={entry.id} title={entry.title} description={entry.description} modName={nested ? entry.mod_name : null} />
      <div className="command-rule-line">
        <span>{t.ref_address}</span>
        <b>→</b>
        <span>{t.ref_directive}</span>
        <small>{t.ref_up_to(entry.max_subjects)}</small>
      </div>
      <section className="command-subjects" aria-labelledby={`${entry.id}-subjects`}>
        <h5 id={`${entry.id}-subjects`}>{t.ref_addressees}</h5>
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
        <h5 id={`${entry.id}-directives`}>{t.ref_directives}</h5>
        {entry.directives.map((directive) => (
          <article className="command-directive" key={directive.id}>
            <EntryHeading
              id={directive.id}
              title={directive.title}
              description={directive.description}
              modName={directive.mod_name}
              action={directive.action}
            />
            <div className="command-action-chain" aria-label={t.ref_key_seq_aria}>
              <span>{t.ref_addressee_key}</span>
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

export function CommandTree({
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
        modName={entry.mod_name}
        action={entry.action}
      />
      <PhraseList phrases={entry.phrases} query={query} />
    </article>
  );
}
