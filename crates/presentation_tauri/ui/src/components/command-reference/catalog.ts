import type { Dict } from "../../i18n";
import type { CommandActionDto, CommandCatalogEntryDto, CommandCatalogSubjectDto, CommandCatalogDirectiveDto, CommandCatalogDto } from "../../types";

export function actionLabel(action: CommandActionDto | null, t: Dict): string {
  if (!action) return t.ref_no_binding;
  switch (action.type) {
    case "key_press":
      return action.key.replace(/_/g, " ").toUpperCase();
    case "key_hold":
      return t.ref_hold(
        action.key.replace(/_/g, " ").toUpperCase(),
        action.duration_ms,
      );
    case "combo":
      return action.keys.map((key) => key.replace(/_/g, " ").toUpperCase()).join(" + ");
    case "system_action":
      return t.ref_system_action;
  }
}

function actionSearchText(action: CommandActionDto | null): string {
  if (!action) return "";
  if (action.type === "combo") return action.keys.join(" ");
  if (action.type === "system_action") return action.name;
  return action.key;
}

export function normalized(value: string): string {
  return value.toLocaleLowerCase().replace(/ё/g, "е").replace(/’/g, "'");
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
    directive.mod_name,
    directive.description ?? "",
    ...directive.phrases,
    actionSearchText(directive.action),
  ].join(" ");
}

export function entryText(entry: CommandCatalogEntryDto): string {
  const base = [entry.id, entry.title, entry.description ?? "", entry.mod_name];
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

export type OrderEntry = Extract<CommandCatalogEntryDto, { kind: "subject_directive" }>;

export interface ReferenceItem {
  key: string;
  groupId: string;
  groupTitle: string;
  modName: string | null;
  title: string;
  description: string | null;
  entry: CommandCatalogEntryDto;
  directive?: CommandCatalogDirectiveDto;
  searchText: string;
}

export function compatibleSubjects(order: OrderEntry, directive: CommandCatalogDirectiveDto) {
  return order.subjects.filter(subject =>
    directive.allowed_subject_groups.length === 0 ||
    subject.groups.some(group => directive.allowed_subject_groups.includes(group)),
  );
}

export function catalogItems(catalog: CommandCatalogDto): ReferenceItem[] {
  return catalog.groups.flatMap((group, groupIndex) => group.entries.flatMap((entry, entryIndex) => {
    const base = {
      groupId: group.id,
      groupTitle: group.title,
      entry,
      key: `${groupIndex}:${entryIndex}`,
      title: entry.title,
      description: entry.description,
      modName: entry.mod_name,
    };
    if (entry.kind !== "subject_directive") {
      return [{ ...base, searchText: normalized(entryText(entry)) }];
    }
    return entry.directives.map((directive, index) => ({
      ...base,
      key: `${base.key}:${index}`,
      title: directive.title,
      description: directive.description,
      modName: directive.mod_name,
      directive,
      searchText: normalized([
        entry.id, entry.title, entry.description ?? "", directiveText(directive),
        ...compatibleSubjects(entry, directive).map(subjectText),
      ].join(" ")),
    }));
  }));
}
