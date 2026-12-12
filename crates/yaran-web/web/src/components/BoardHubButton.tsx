import { ClipboardList } from "lucide-react"

import { Button } from "@yaran/ui-kit/button"
import { cn } from "@yaran/ui-kit/cn"
import { SimpleTooltip } from "@/components/SimpleTooltip"
import { openBoard } from "@/lib/store"
import { useBoardWaiting } from "@/lib/useBoardWaiting"

// The way to the human board beside Settings on both surfaces. A desktop label
// makes it discoverable; the phone keeps its icon and touch-sized count badge.
export function BoardHubButton({
  size = "mobile",
}: {
  size?: "desktop" | "mobile"
}) {
  const waiting = useBoardWaiting()
  const mobile = size === "mobile"
  return (
    <SimpleTooltip content={mobile ? null : "Tasks for Human"}>
      <Button
        variant={mobile ? "ghost" : "outline"}
        size={mobile ? "icon" : "default"}
        className={cn(
          "relative shrink-0",
          mobile && "size-11 [&_svg:not([class*='size-'])]:size-5",
        )}
        aria-label={
          waiting ? `Tasks for Human, ${waiting} waiting on you` : "Tasks for Human"
        }
        onClick={openBoard}
      >
        <ClipboardList />
        {mobile ? null : <span className="hidden xl:inline">Tasks for Human</span>}
        {waiting ? (
          <span
            aria-hidden
            className={cn(
              "min-w-4 rounded-full bg-primary px-1 text-center text-[10px] leading-4 font-medium text-primary-foreground tabular-nums",
              mobile && "absolute top-1 right-1",
            )}
          >
            {waiting > 99 ? "99+" : waiting}
          </span>
        ) : null}
      </Button>
    </SimpleTooltip>
  )
}
