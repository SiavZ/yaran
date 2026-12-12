// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest"
import { cleanup, fireEvent, render, screen } from "@testing-library/react"

import type { BoardCard, BoardView } from "@/lib/boardApi"

vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new Error("offline test"))))
vi.stubGlobal("matchMedia", vi.fn((media: string) => ({
  matches: false, media, addEventListener() {}, removeEventListener() {},
  addListener() {}, removeListener() {},
})))
const memory = new Map<string, string>()
vi.stubGlobal("localStorage", {
  getItem: (key: string) => memory.get(key) ?? null,
  setItem: (key: string, value: string) => void memory.set(key, value),
  removeItem: (key: string) => void memory.delete(key),
  clear: () => memory.clear(),
})

const { BoardHubButton } = await import("./BoardHubButton")
const { InsetHeader } = await import("./InsetHeader")
const { BoardDialog } = await import("./BoardDialog")
const { boardApi } = await import("@/lib/boardApi")
const store = await import("@/lib/store")

function board(count: number): BoardView {
  return {
    people: [], categories: [], me: null, problems: [],
    cards: Array.from({ length: count }, (_, id): BoardCard => ({
      id, kind: "task", title: `Task ${id}`, label: `#${id}`, waiting: false,
      reply_agent: null, created_at: "2026-12-01T00:00:00Z", updated_at: "2026-12-01T00:00:00Z",
    })),
  }
}

afterEach(() => {
  cleanup()
  store.closeBoard()
  vi.restoreAllMocks()
})

describe("BoardHubButton", () => {
  it("opens the actual board through the store from the labelled desktop entry", async () => {
    vi.spyOn(boardApi, "get").mockResolvedValue(board(2))
    render(<><InsetHeader /><BoardDialog /></>)
    const button = await screen.findByRole("button", { name: "Tasks for Human, 2 waiting on you" })
    expect(button.textContent).toContain("Tasks for Human")
    expect(screen.getByText("Tasks for Human").className).toContain("hidden xl:inline")
    expect(button.className).toContain("h-8")
    expect(screen.queryByRole("dialog")).toBeNull()

    fireEvent.click(button)
    expect(store.getSnapshot().boardOpen).toBe(true)
    expect(await screen.findByRole("dialog", { name: "Tasks for Human" })).toBeTruthy()
    expect(await screen.findByText("Task 0")).toBeTruthy()
    fireEvent.click(screen.getByRole("button", { name: "Done" }))
    expect(store.getSnapshot().boardOpen).toBe(false)
  })

  it("keeps the phone icon and touch size, capping only the visible badge", async () => {
    vi.spyOn(boardApi, "get").mockResolvedValue(board(105))
    render(<BoardHubButton />)
    const button = await screen.findByRole("button", { name: "Tasks for Human, 105 waiting on you" })
    expect(button.className).toContain("size-11")
    expect(button.textContent).toBe("99+")
  })

  it("keeps the board reachable when no cards wait", async () => {
    vi.spyOn(boardApi, "get").mockResolvedValue(board(0))
    render(<BoardHubButton size="desktop" />)
    expect(screen.getByRole("button", { name: "Tasks for Human" }).textContent).toBe("Tasks for Human")
  })
})
