import { describe, expect, it } from "vitest"

import {
  UNASSIGNED,
  assignable,
  boardSections,
  defaultQueue,
  inCategory,
  inQueue,
  queueLabel,
  sameCategory,
  waitingCount,
} from "./board"
import type { BoardCard } from "./boardApi"

function card(over: Partial<BoardCard>): BoardCard {
  return {
    id: 1,
    kind: "task",
    title: "t",
    created_at: "2026-11-19T00:00:00Z",
    updated_at: "2026-11-19T00:00:00Z",
    label: "#1",
    waiting: false,
    reply_agent: null,
    ...over,
  }
}

describe("board", () => {
  it("puts an unassigned card in the Unassigned queue and an assigned one in its person's", () => {
    expect(inQueue(card({}), "Sam")).toBe(false)
    expect(inQueue(card({}), UNASSIGNED)).toBe(true)
    expect(inQueue(card({}), null)).toBe(true)
    expect(inQueue(card({ assignee: "sam " }), "Sam")).toBe(true)
    expect(inQueue(card({ assignee: "Alex" }), "Sam")).toBe(false)
    expect(inQueue(card({ assignee: "Alex" }), UNASSIGNED)).toBe(false)
    expect(inQueue(card({ assignee: "Alex" }), null)).toBe(true)
    expect([queueLabel("Sam"), queueLabel(UNASSIGNED), queueLabel(null)]).toEqual([
      "Sam",
      "Unassigned",
      "All",
    ])
  })

  it("matches category spellings as core does", () => {
    expect(sameCategory("Business logic", "business-logic")).toBe(true)
    expect(sameCategory("Business logic", " BUSINESS_logic ")).toBe(true)
    expect(sameCategory("Business", "Business logic")).toBe(false)
  })

  it("filters by category as core does, every card passing with no filter", () => {
    expect(inCategory(card({ category: "Business logic" }), "business-logic")).toBe(true)
    expect(inCategory(card({ category: "Finance" }), "Technical")).toBe(false)
    expect(inCategory(card({}), "Finance")).toBe(false)
    expect(inCategory(card({}), null)).toBe(true)
    const cards = [card({ id: 1, category: "Finance" }), card({ id: 2 })]
    expect(boardSections(cards, null, "finance").flatMap((s) => s.cards.map((c) => c.id))).toEqual([1])
  })

  it("opens on me's queue, else the first person's, else every card", () => {
    expect(defaultQueue({ people: ["Sam", "Alex"], me: "alex" })).toBe("Alex")
    expect(defaultQueue({ people: ["Sam", "Alex"], me: null })).toBe("Sam")
    expect(defaultQueue({ people: [], me: "Sam" })).toBe(null)
  })

  it("groups open cards by kind in board order, Done last, empty groups left out", () => {
    const cards = [
      card({ id: 1, kind: "info" }),
      card({ id: 2, kind: "task" }),
      card({ id: 3, kind: "confirm", resolved_at: "2026-11-19T01:00:00Z" }),
    ]
    expect(boardSections(cards, null).map((s) => [s.heading, s.cards.map((c) => c.id)])).toEqual([
      ["Tasks for you", [2]],
      ["What happened", [1]],
      ["Done", [3]],
    ])
  })

  it("groups open cards by category as core does: configured ones in order, others next, none last", () => {
    const cards = [
      card({ id: 1, category: "finance" }),
      card({ id: 2 }),
      card({ id: 3, category: "Hiring" }),
      card({ id: 4, category: "Technical" }),
      card({ id: 5, category: "hiring" }),
      card({ id: 6, category: "Technical", resolved_at: "2026-11-19T01:00:00Z" }),
    ]
    const sections = boardSections(cards, null, null, "category", ["Technical", "Finance", "Legal"])
    expect(sections.map((s) => [s.heading, s.cards.map((c) => c.id)])).toEqual([
      ["Technical", [4]],
      ["Finance", [1]],
      ["Hiring", [3, 5]],
      ["No category", [2]],
      ["Done", [6]],
    ])
  })

  it("keys each group stably and uniquely, whichever groups are empty or however a category is named", () => {
    const keys = (cards: ReturnType<typeof card>[], grouping: "kind" | "category" = "kind") =>
      boardSections(cards, null, null, grouping).map((s) => s.key)
    expect(keys([card({ id: 1, kind: "task" }), card({ id: 2, kind: "validate" })])).toEqual(["kind:task", "kind:validate"])
    expect(keys([card({ id: 2, kind: "validate" })])).toEqual(["kind:validate"])
    const named = [
      card({ id: 1, category: "Done" }),
      card({ id: 2 }),
      card({ id: 3, category: "No category" }),
      card({ id: 4, resolved_at: "2026-11-19T01:00:00Z" }),
    ]
    expect(keys(named, "category")).toEqual(["category:Done", "category:No category", "none", "done"])
  })

  it("counts open cards that wait on a person, not news", () => {
    const cards = [
      card({ id: 1, kind: "info" }),
      card({ id: 2, kind: "validate" }),
      card({ id: 3, kind: "task", assignee: "Alex" }),
    ]
    expect(waitingCount(cards, null)).toBe(2)
    expect(waitingCount(cards, "Sam")).toBe(0)
    expect(waitingCount(cards, "Alex")).toBe(1)
    expect(waitingCount(cards, UNASSIGNED)).toBe(1)
  })

  it("hands over only open tasks, and only on a board with more than one person", () => {
    const people = ["Sam", "Alex"]
    expect(assignable(card({ kind: "task" }), people)).toBe(true)
    expect(assignable(card({ kind: "confirm" }), people)).toBe(false)
    expect(assignable(card({ kind: "task", resolved_at: "2026-11-19T01:00:00Z" }), people)).toBe(false)
    expect(assignable(card({ kind: "task" }), ["Sam"])).toBe(false)
  })
})
