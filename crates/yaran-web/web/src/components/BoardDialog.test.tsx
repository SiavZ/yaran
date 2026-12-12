// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react"

import type { BoardCard, BoardView } from "@/lib/boardApi"
import { proseText, type Prose } from "@/lib/prose"
import type { YaranState } from "@/lib/store"

const closeBoard = vi.fn()
vi.mock("@/lib/store", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/store")>()
  return {
    ...actual,
    useYaran: () => ({ boardOpen: true }) as unknown as YaranState,
    closeBoard: () => closeBoard(),
  }
})

const api = {
  get: vi.fn(),
  resolve: vi.fn(),
  reopen: vi.fn(),
  reply: vi.fn(),
  assign: vi.fn(),
  priority: vi.fn(),
  category: vi.fn(),
  requestSummary: vi.fn(),
}
vi.mock("@/lib/boardApi", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/boardApi")>()
  return { ...actual, boardApi: api }
})

const notifySuccess = vi.fn()
const notifyError = vi.fn()
vi.mock("@/lib/notify", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/notify")>()
  return {
    ...actual,
    notifySuccess: (m: unknown) => notifySuccess(m),
    notifyError: (m: unknown) => notifyError(m),
  }
})

vi.stubGlobal(
  "matchMedia",
  vi.fn((query: string) => ({
    matches: false,
    media: query,
    onchange: null,
    addEventListener: () => {},
    removeEventListener: () => {},
    addListener: () => {},
    removeListener: () => {},
    dispatchEvent: () => false,
  })),
)
const { BoardDialog } = await import("./BoardDialog")

function card(over: Partial<BoardCard> & { id: number }): BoardCard {
  return {
    kind: "task",
    title: `card ${over.id}`,
    created_at: "2026-11-19T00:00:00Z",
    updated_at: "2026-11-19T00:00:00Z",
    label: `#${over.id}`,
    waiting: false,
    reply_agent: null,
    // In my queue, the one the dialog opens on, unless a test says otherwise.
    assignee: "Sam",
    ...over,
  }
}

function board(cards: BoardCard[]): BoardView {
  return { people: ["Sam", "Alex"], categories: ["Technical", "Finance"], me: "Sam", cards, problems: [] }
}

/** The plain spelling of the last success toast. */
function lastToast(): string {
  const notice = notifySuccess.mock.calls.at(-1)?.[0] as string | Prose
  return typeof notice === "string" ? notice : proseText(notice)
}

beforeEach(() => {
  vi.clearAllMocks()
  localStorage.clear()
  api.resolve.mockResolvedValue({ changed: true })
  api.reply.mockResolvedValue({ sent_to: "Fixer" })
  api.assign.mockResolvedValue({ changed: true })
  api.priority.mockResolvedValue({ changed: true })
  api.category.mockResolvedValue({ changed: true })
})

afterEach(() => cleanup())

describe("BoardDialog", () => {
  it("puts the whole-card TL;DR before the detail and conversation", async () => {
    api.get.mockResolvedValue(board([card({
      id: 10, title: "Ship the fix?", detail: "Original request",
      summary_current: true,
      summary: { text: "Approved; waiting for CI.", revision: "v1", at: "2026-11-25T00:00:00Z" },
      thread: [{ at: "2026-11-25T00:00:00Z", from: "Sam", text: "Please check CI first" }],
    })]))
    render(<BoardDialog />)
    fireEvent.click(await screen.findByText("Ship the fix?"))
    expect(screen.getByRole("region", { name: "TL;DR" }).textContent).toContain("Approved; waiting for CI.")
    const text = screen.getByRole("dialog").textContent!
    expect(text.indexOf("Approved; waiting for CI.")).toBeLessThan(text.indexOf("Original request"))
    expect(text.indexOf("Original request")).toBeLessThan(text.indexOf("Please check CI first"))
    expect(api.requestSummary).not.toHaveBeenCalled()
  })

  it("opens on my queue, keeps unassigned cards under Unassigned, and All shows every queue", async () => {
    localStorage.setItem("yaran:board-grouping", "kind")
    api.get.mockResolvedValue(
      board([
        card({ id: 1, title: "Approve the terms" }),
        card({ id: 2, kind: "validate", title: "Check the phone page", assignee: "Alex" }),
        card({ id: 3, kind: "info", title: "Merged the fix", assignee: undefined, category: "Technical" }),
      ]),
    )
    render(<BoardDialog />)

    expect(await screen.findByText("Approve the terms")).toBeTruthy()
    expect(screen.getByText("Tasks for you (1)")).toBeTruthy()
    expect(screen.queryByText("Merged the fix")).toBeNull()
    expect(screen.queryByText("Check the phone page")).toBeNull()

    fireEvent.click(screen.getByRole("button", { name: /^Unassigned/ }))
    expect(screen.getByText("Merged the fix")).toBeTruthy()
    expect(screen.getByText("Technical")).toBeTruthy()
    expect(screen.queryByText("Approve the terms")).toBeNull()

    fireEvent.click(screen.getByRole("button", { name: /^All/ }))
    expect(screen.getByText("Check the phone page")).toBeTruthy()
    expect(screen.getByText("Validation (1)")).toBeTruthy()
  })

  it("files a card under a category and says so", async () => {
    api.get.mockResolvedValue(board([card({ id: 8, title: "Renew the domain" })]))
    render(<BoardDialog />)
    fireEvent.click(await screen.findByText("Renew the domain"))

    fireEvent.click(screen.getByRole("button", { name: /Category: none/ }))
    fireEvent.click(await screen.findByRole("menuitem", { name: "Finance" }))
    await waitFor(() => expect(api.category).toHaveBeenCalledWith(8, "Finance"))
    expect(lastToast()).toContain("filed under")
  })

  it("narrows the list to one category and keeps the queue counts whole", async () => {
    api.get.mockResolvedValue(
      board([
        card({ id: 1, title: "Renew the domain", category: "Finance" }),
        card({ id: 2, title: "Rotate the keys", category: "Technical" }),
      ]),
    )
    render(<BoardDialog />)
    await screen.findByText("Rotate the keys")

    fireEvent.click(screen.getByRole("button", { name: /Showing: every category/ }))
    fireEvent.click(await screen.findByRole("menuitem", { name: "Finance" }))
    await waitFor(() => expect(screen.queryByText("Rotate the keys")).toBeNull())
    expect(screen.getByText("Renew the domain")).toBeTruthy()
    expect(screen.getByRole("button", { name: /^Sam\s*2$/ })).toBeTruthy()

    fireEvent.click(screen.getByRole("button", { name: /Showing: Finance/ }))
    fireEvent.click(await screen.findByRole("menuitem", { name: "Every category" }))
    await screen.findByText("Rotate the keys")
  })

  it("says so when nothing is filed under the category shown", async () => {
    api.get.mockResolvedValue(board([card({ id: 1, title: "Renew the domain", category: "Finance" })]))
    render(<BoardDialog />)
    await screen.findByText("Renew the domain")
    fireEvent.click(screen.getByRole("button", { name: /Showing: every category/ }))
    fireEvent.click(await screen.findByRole("menuitem", { name: "Technical" }))
    await screen.findByText(/Nothing here is filed under/)
    expect(screen.queryByText("Renew the domain")).toBeNull()
  })

  it("defaults to category groups and remembers explicit kind and category choices", async () => {
    api.get.mockResolvedValue(
      board([
        card({ id: 1, title: "Renew the domain", category: "Finance" }),
        card({ id: 2, kind: "validate", title: "Check the keys", category: "Technical" }),
        card({ id: 3, title: "Pick a date" }),
      ]),
    )
    render(<BoardDialog />)
    await screen.findByText("Pick a date")
    expect(screen.getByRole("button", { name: "By category" }).getAttribute("aria-pressed")).toBe("true")
    const headings = screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)
    expect(headings).toEqual(["Technical (1)", "Finance (1)", "No category (1)"])
    expect(screen.getByText("validate")).toBeTruthy()

    fireEvent.click(screen.getByRole("button", { name: "By category" }))
    expect(screen.getByText("Tasks for you (2)")).toBeTruthy()
    cleanup()
    render(<BoardDialog />)
    expect(await screen.findByText("Tasks for you (2)")).toBeTruthy()
    expect(screen.getByRole("button", { name: "By category" }).getAttribute("aria-pressed")).toBe("false")
    fireEvent.click(screen.getByRole("button", { name: "By category" }))
    cleanup()
    render(<BoardDialog />)
    expect(await screen.findByText("No category (1)")).toBeTruthy()
  })

  it("groups by kind, with no switch, when a remembered category view has nothing to group", async () => {
    localStorage.setItem("yaran:board-grouping", "category")
    api.get.mockResolvedValue({ ...board([card({ id: 1, title: "Pick a date" })]), categories: [] })
    render(<BoardDialog />)
    await screen.findByText("Pick a date")
    expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Tasks for you (1)"])
    expect(screen.queryByRole("button", { name: "By category" })).toBeNull()
  })

  it("keeps focus on a card when a group above it empties on the next poll", async () => {
    localStorage.setItem("yaran:board-grouping", "kind")
    const check = card({ id: 2, kind: "validate", title: "Check the page" })
    api.get.mockResolvedValue(board([card({ id: 1, title: "Approve the terms" }), check]))
    render(<BoardDialog />)
    const row = (await screen.findByText("Check the page")).closest("button")!
    row.focus()

    api.get.mockResolvedValue(board([card({ id: 1, title: "Approve the terms", resolved_at: "2026-11-19T01:00:00Z" }), check]))
    await act(async () => {
      document.dispatchEvent(new Event("visibilitychange"))
    })
    await waitFor(() => expect(screen.queryByText("Tasks for you (1)")).toBeNull())
    expect(document.activeElement).toBe(row)
  })

  it("marks a card done from its view when the reply box is empty", async () => {
    api.get.mockResolvedValue(board([card({ id: 4, title: "Merge it?" })]))
    render(<BoardDialog />)
    fireEvent.click(await screen.findByText("Merge it?"))

    fireEvent.click(screen.getByRole("button", { name: /Mark done/ }))
    await waitFor(() => expect(api.resolve).toHaveBeenCalledWith(4))
    expect(api.reply).not.toHaveBeenCalled()
    expect(lastToast()).toContain("done")
  })

  it("sends a reply to the agent that posted the card and says so", async () => {
    api.get.mockResolvedValue(
      board([card({ id: 5, title: "Roll it?", reply_agent: "Fixer" })]),
    )
    render(<BoardDialog />)
    fireEvent.click(await screen.findByText("Roll it?"))
    expect(screen.getByText(/Your reply goes to/)).toBeTruthy()

    fireEvent.change(screen.getByPlaceholderText("Reply…"), {
      target: { value: "yes, roll it" },
    })
    fireEvent.click(screen.getByRole("button", { name: /^Send$/ }))
    await waitFor(() => expect(api.reply).toHaveBeenCalledWith(5, "yes, roll it", false))
    expect(lastToast()).toContain("sent to")
    expect(lastToast()).toContain("Fixer")
  })

  it("hands an open task to another queue and changes its priority", async () => {
    api.get.mockResolvedValue(board([card({ id: 6, title: "Pay the invoice" })]))
    render(<BoardDialog />)
    fireEvent.click(await screen.findByText("Pay the invoice"))

    fireEvent.click(screen.getByRole("button", { name: /Assign/ }))
    fireEvent.click(await screen.findByRole("menuitem", { name: "Alex" }))
    await waitFor(() => expect(api.assign).toHaveBeenCalledWith(6, "Alex"))

    fireEvent.click(screen.getByRole("button", { name: /Priority/ }))
    fireEvent.click(await screen.findByRole("menuitem", { name: "high" }))
    await waitFor(() => expect(api.priority).toHaveBeenCalledWith(6, "high"))
  })

  it("offers no Assign for a card that is not a task", async () => {
    api.get.mockResolvedValue(
      board([card({ id: 7, kind: "confirm", title: "Drop the table?" })]),
    )
    render(<BoardDialog />)
    fireEvent.click(await screen.findByText("Drop the table?"))
    expect(screen.getByRole("button", { name: /Priority/ })).toBeTruthy()
    expect(screen.queryByRole("button", { name: /Assign/ })).toBeNull()
  })
})
