// Pure decisions for the Board dialog: which queue a card is in, and how the
// list groups. The groups and their order mirror the terminal UI's board
// (`yaran_core::human_board::CardKind::heading`, and `category::by_category`
// for the category view), and the server already sends the open cards in
// board order (kind, urgency, newest first).

import type { BoardCard, BoardView, CardKind, CardPriority } from "./boardApi"

const HEADINGS: Record<CardKind, string> = {
  task: "Tasks for you",
  validate: "Validation",
  confirm: "Confirmation needed",
  info: "What happened",
}
const KIND_ORDER: CardKind[] = ["task", "validate", "confirm", "info"]
export const DONE_HEADING = "Done"
export const NO_CATEGORY_HEADING = "No category"

/** How the list groups its open cards: a heading per kind, or per category. */
export type Grouping = "kind" | "category"

/** Names are matched case-insensitively, ignoring surrounding space, as core does. */
export function samePerson(a: string, b: string): boolean {
  return a.trim().toLowerCase() === b.trim().toLowerCase()
}

export function isOpen(card: BoardCard): boolean {
  return card.resolved_at === undefined || card.resolved_at === null
}

/** The queue of the cards assigned to nobody yet. A symbol, so no person's name can collide with it. */
export const UNASSIGNED: unique symbol = Symbol("unassigned")

/** A person's queue, the Unassigned one, or every card (`null`). */
export type Queue = string | null | typeof UNASSIGNED

/** What a queue button says. */
export function queueLabel(queue: Queue): string {
  if (queue === null) return "All"
  if (queue === UNASSIGNED) return "Unassigned"
  return queue
}

/** Whether `card` is in `queue`: a person's holds only the cards assigned to them, as core's `Card::is_in`. */
export function inQueue(card: BoardCard, queue: Queue): boolean {
  if (queue === null) return true
  if (queue === UNASSIGNED) return !card.assignee
  return card.assignee !== undefined && samePerson(card.assignee, queue)
}

/** Category spellings match ignoring case, with a dash or underscore standing for a space, as core's `same_category`. */
export function sameCategory(a: string, b: string): boolean {
  const key = (s: string) => s.toLowerCase().split(/[\s_-]+/).filter(Boolean).join(" ")
  return key(a) === key(b)
}

/** Whether `card` passes the list's category filter; `null` lets every card through. */
export function inCategory(card: BoardCard, category: string | null): boolean {
  return category === null || (card.category !== undefined && card.category !== null && sameCategory(card.category, category))
}

/** The queue the dialog opens on: `me`'s when they are on the board, else the first person's, else every card. */
export function defaultQueue(view: Pick<BoardView, "people" | "me">): string | null {
  const mine = view.me === null ? undefined : view.people.find((p) => samePerson(p, view.me!))
  return mine ?? view.people[0] ?? null
}

export interface BoardSection {
  /** Stable across polls and unique on the list, so a group emptying above leaves the rest mounted. */
  key: string
  heading: string
  cards: BoardCard[]
}

/** The list's groups for `queue` under `category`, by `grouping`, empty groups left out, Done last. */
export function boardSections(
  cards: BoardCard[],
  queue: Queue,
  category: string | null = null,
  grouping: Grouping = "kind",
  categories: string[] = [],
): BoardSection[] {
  const shown = cards.filter((c) => inQueue(c, queue) && inCategory(c, category))
  const open = shown.filter(isOpen)
  const sections: BoardSection[] =
    grouping === "kind"
      ? KIND_ORDER.map((kind) => ({ key: `kind:${kind}`, heading: HEADINGS[kind], cards: open.filter((c) => c.kind === kind) }))
      : byCategory(open, categories)
  sections.push({ key: "done", heading: DONE_HEADING, cards: shown.filter((c) => !isOpen(c)) })
  return sections.filter((s) => s.cards.length > 0)
}

/** `categories` in order, any other category in order of first appearance, then the cards with none, as core's `by_category`. */
function byCategory(open: BoardCard[], categories: string[]): BoardSection[] {
  const section = (heading: string): BoardSection => ({ key: `category:${heading}`, heading, cards: [] })
  const sections: BoardSection[] = categories.map(section)
  const none: BoardSection = { key: "none", heading: NO_CATEGORY_HEADING, cards: [] }
  for (const card of open) {
    const filed = card.category
    if (!filed) {
      none.cards.push(card)
      continue
    }
    let group = sections.find((s) => sameCategory(s.heading, filed))
    if (group === undefined) {
      group = section(filed)
      sections.push(group)
    }
    group.cards.push(card)
  }
  return [...sections, none]
}

/** How many open cards in `queue` wait on a person (news waits on nobody). */
export function waitingCount(cards: BoardCard[], queue: Queue): number {
  return cards.filter((c) => isOpen(c) && c.kind !== "info" && inQueue(c, queue)).length
}

/**
 * Whether `card` can be handed to someone else's queue: an open task on a board
 * with more than one person, as in the terminal UI. News, validations and
 * confirmations stay with whoever they were posted for.
 */
export function assignable(card: BoardCard, people: string[]): boolean {
  return isOpen(card) && card.kind === "task" && people.length > 1
}

export const PRIORITIES: CardPriority[] = ["critical", "high", "normal", "low"]

/** The marker a list row wears for an unusual priority, as the terminal UI's. */
export function priorityMarker(card: BoardCard): string | null {
  switch (card.priority) {
    case "critical":
      return "!!"
    case "high":
      return "!"
    case "low":
      return "↓"
    default:
      return null
  }
}
