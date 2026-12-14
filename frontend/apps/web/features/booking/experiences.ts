import { MAX_SELECTED_EXPERIENCES, type PublicExperience } from "@superhost/validation";

/*
 * The booking form's experience selection (design-tokens.md §6; api.md §31.3): a guest ticks at most
 * eight of the stay's experiences and may leave a short note on each. Pure functions over the
 * selection so the max-eight rule and the totals are testable without a browser.
 */

export interface SelectedExperience {
  experienceId: string;
  note: string;
}

export function toggleExperience(
  selection: readonly SelectedExperience[],
  experienceId: string,
  limit: number = MAX_SELECTED_EXPERIENCES,
): SelectedExperience[] {
  if (selection.some((item) => item.experienceId === experienceId)) {
    return selection.filter((item) => item.experienceId !== experienceId);
  }
  if (selection.length >= limit) return [...selection];
  return [...selection, { experienceId, note: "" }];
}

export function setExperienceNote(
  selection: readonly SelectedExperience[],
  experienceId: string,
  note: string,
): SelectedExperience[] {
  return selection.map((item) => (item.experienceId === experienceId ? { ...item, note } : item));
}

export function selectedExperienceIds(selection: readonly SelectedExperience[]): string[] {
  return selection.map((item) => item.experienceId);
}

export function experienceChoices(
  selection: readonly SelectedExperience[],
): { experienceId: string; note?: string }[] {
  return selection.map((item) => {
    const note = item.note.trim();
    return note.length > 0
      ? { experienceId: item.experienceId, note }
      : { experienceId: item.experienceId };
  });
}

export function selectedExperiences(
  experiences: readonly PublicExperience[],
  selection: readonly SelectedExperience[],
): PublicExperience[] {
  const ids = new Set(selectedExperienceIds(selection));
  return experiences.filter((experience) => ids.has(experience.id));
}
