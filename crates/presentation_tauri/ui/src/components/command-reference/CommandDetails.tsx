import { useState } from "react";
import { useI18n } from "../../i18n";
import { ActionBadge, CommandTree, PhraseList } from "./CommandTree";
import { ModAttribution } from "./ModAttribution";
import { compatibleSubjects, normalized, type ReferenceItem } from "./catalog";

export function CommandDetails({ item, query }: { item: ReferenceItem; query: string }) {
  const { t } = useI18n();
  const [subjectId, setSubjectId] = useState<string | null>(null);
  const order = item.entry.kind === "subject_directive" ? item.entry : null;
  const subjects = order && item.directive ? compatibleSubjects(order, item.directive) : [];
  const subject = subjects.find(value => value.id === subjectId) ?? subjects[0];
  const leaf = item.entry.kind === "leaf" ? item.entry : null;
  const command = item.directive ?? leaf;
  const phrases = command?.phrases ?? [];
  const phrase = phrases.find(value => query && normalized(value).includes(query)) ?? phrases[0];
  const subjectPhrase = subject?.phrases.find(value => query && normalized(value).includes(query)) ?? subject?.phrases[0];
  const example = phrase && (!order || subjectPhrase)
    ? [order ? subjectPhrase : null, phrase].filter(Boolean).join(", ")
    : null;

  return (
    <>
      <h2>{item.title}</h2>
      {item.modName && <ModAttribution name={item.modName} />}
      {item.description && <p className="reference-description">{item.description}</p>}
      {command ? (
        <>
          {order && (
            <fieldset className="reference-subjects">
              <legend>{t.ref_choose_subject}</legend>
              <div className="reference-subject-buttons">
                {subjects.map(value => (
                  <button type="button" key={value.id} aria-pressed={subject?.id === value.id}
                    onClick={() => setSubjectId(value.id)}>{value.title}</button>
                ))}
              </div>
              {!subject && <p>{t.ref_no_subject}</p>}
            </fieldset>
          )}
          <div className="reference-example">
            <h3>{t.ref_say}</h3>
            <p>{example ? `«${example}»` : t.ref_no_phrase}</p>
            <small>{order ? t.ref_one_utterance : t.ref_single_phrase}</small>
          </div>
          <section className="reference-binding" aria-label={t.ref_key_seq_aria}>
            <h3>{t.ref_keys}</h3>
            <div className="reference-key-chain">
              {order && subject && <><ActionBadge action={subject.action} /><span>{t.ref_then}</span></>}
              <ActionBadge action={command.action} />
            </div>
          </section>
          <details className="reference-alternatives" open>
            <summary>{t.ref_variants(phrases.length)}</summary>
            <PhraseList phrases={phrases} query={query} />
          </details>
          {order && subject && (
            <details className="reference-alternatives">
              <summary>{t.ref_subject_variants}</summary>
              <PhraseList phrases={subject.phrases} query={query} />
              {subject.description && <p>{subject.description}</p>}
              <p>{t.ref_multiple_subjects(order.max_subjects)}</p>
              <p>{subject.can_combine ? t.ref_subject_combinable : t.ref_subject_exclusive}</p>
            </details>
          )}
        </>
      ) : <CommandTree entry={item.entry} query={query} />}
    </>
  );
}
