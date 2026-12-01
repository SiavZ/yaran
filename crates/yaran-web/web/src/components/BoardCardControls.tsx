import { Check, ChevronDown, Flag, Tag, UserRound } from "lucide-react"
import type { ReactNode } from "react"

import { Button } from "@yaran/ui-kit/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@yaran/ui-kit/dropdown-menu"
import { PRIORITIES, assignable, sameCategory } from "@/lib/board"
import { boardApi, type BoardCard, type CardPriority } from "@/lib/boardApi"
import type { Notice } from "@/lib/notify"
import { chip, prose } from "@/lib/prose"

// An open board card's controls: how urgent it is, whose queue it is in, and
// what it is about. Each runs through the dialog's `act`, which owns the busy
// state, the toast and the re-read. Also the list's filter by category.

type Act = (work: () => Promise<Notice>) => Promise<void>

export function BoardCardControls({
  card,
  people,
  categories,
  busy,
  act,
}: {
  card: BoardCard
  people: string[]
  categories: string[]
  busy: boolean
  act: Act
}) {
  const setPriority = (priority: CardPriority) =>
    act(async () => {
      const { changed } = await boardApi.priority(card.id, priority)
      return changed
        ? prose`Card ${chip(card.label)} is now ${priority} priority.`
        : prose`Card ${chip(card.label)} already was ${priority} priority.`
    })

  const assign = (person: string | null) =>
    act(async () => {
      const { changed } = await boardApi.assign(card.id, person)
      const queue = person === null ? prose`the Unassigned queue` : prose`the queue of ${chip(person)}`
      return changed
        ? prose`Card ${chip(card.label)} is now in ${queue}.`
        : prose`Card ${chip(card.label)} already was in ${queue}.`
    })

  const file = (category: string | null) =>
    act(async () => {
      const { changed } = await boardApi.category(card.id, category)
      if (category === null) {
        return changed
          ? prose`Card ${chip(card.label)} has no category now.`
          : prose`Card ${chip(card.label)} already had no category.`
      }
      return changed
        ? prose`Card ${chip(card.label)} is now filed under ${chip(category)}.`
        : prose`Card ${chip(card.label)} already was filed under ${chip(category)}.`
    })

  const filedUnder = (category: string | null) =>
    category === null ? !card.category : card.category !== undefined && sameCategory(card.category, category)

  return (
    <div className="flex flex-wrap gap-2">
      <Menu busy={busy} icon={<Flag />} label={`Priority: ${card.priority ?? "normal"}`}>
        {PRIORITIES.map((p) => (
          <DropdownMenuItem key={p} onClick={() => void setPriority(p)}>
            <Mark on={(card.priority ?? "normal") === p} />
            {p}
          </DropdownMenuItem>
        ))}
      </Menu>
      {assignable(card, people) ? (
        <Menu busy={busy} icon={<UserRound />} label="Assign">
          {[...people, null].map((person) => (
            <DropdownMenuItem key={person ?? "*unassigned"} onClick={() => void assign(person)}>
              <Mark on={(card.assignee ?? null) === person} />
              {person ?? "Unassigned"}
            </DropdownMenuItem>
          ))}
        </Menu>
      ) : null}
      {categories.length > 0 ? (
        <Menu busy={busy} icon={<Tag />} label={`Category: ${card.category ?? "none"}`}>
          {[...categories, null].map((category) => (
            <DropdownMenuItem key={category ?? "*none"} onClick={() => void file(category)}>
              <Mark on={filedUnder(category)} />
              {category ?? "None"}
            </DropdownMenuItem>
          ))}
        </Menu>
      ) : null}
    </div>
  )
}

/** The list's category filter: every category (`null`), or one alone. */
export function CategoryFilter({
  categories,
  category,
  onCategory,
}: {
  categories: string[]
  category: string | null
  onCategory: (category: string | null) => void
}) {
  return (
    <Menu busy={false} icon={<Tag />} label={`Showing: ${category ?? "every category"}`}>
      {[null, ...categories].map((c) => (
        <DropdownMenuItem key={c ?? "*every"} onClick={() => onCategory(c)}>
          <Mark on={c === category} />
          {c ?? "Every category"}
        </DropdownMenuItem>
      ))}
    </Menu>
  )
}

function Menu({
  busy,
  icon,
  label,
  children,
}: {
  busy: boolean
  icon: ReactNode
  label: string
  children: ReactNode
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={<Button variant="outline" size="sm" disabled={busy} className="pointer-coarse:h-10" />}
      >
        {icon}
        {label}
        <ChevronDown className="opacity-60" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">{children}</DropdownMenuContent>
    </DropdownMenu>
  )
}

/** The leading icon slot of a menu item: a tick on the current choice. */
function Mark({ on }: { on: boolean }) {
  return on ? <Check /> : <span className="size-4" />
}
