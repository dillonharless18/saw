# 148. A plugins view names its project, and the page shows only views of the project it shows

## Context

The page kept the last plugins view across Open, New, Revert and the reopen
at launch. Only the plugin watcher (when the list changes), a scan ending and
a rescan sent another. Slot, track and bus ids come from each project's own
counter, so they repeat across projects: for up to one look of the watcher,
the old project's missing or starting plugins greyed the new project's
effects and instruments with the same ids (bug 580). A view built just before
the swap and delivered after the page had the new project did the same, and
a view of the new project delivered before the open's answer greyed the old
project's strips.

The shell's own list is the new project's as soon as the swap lets go of its
locks: the swap plans the new project's plugins under the plugins lock, and a
chain still to be replaced is told by place, where the new chain's starting
effects outrank it.

## Decision

- **Each plugins view names its project** (`project`): how many projects the
  shell has swapped in before it, read under the plugins lock, which the swap
  holds while it counts. So a view's list and its number always agree.
- **The page asks for the plugins view each time it shows another project,**
  and at launch, and greys nothing until the answer names the project. The
  plugins found stay listed meanwhile.
- **Once the page knows the project, it shows only views of it.** A view of
  any other project, earlier or later, is dropped. A view told while the page
  asks is held: it wins over the answer if it is of the answer's project (as
  at launch before: the watcher tells every later change again), and is
  dropped otherwise. An answer to an ask overtaken by another is dropped.
- **What the page shows is worked out as it draws**, from the view held, the
  project it is known to be of, and the page's own count of projects shown,
  so no frame shows the old list over the new project.
- If the ask fails, the page shows the next view told, as before.

## Consequences

- Nothing of the project just left greys anything on the one shown, not even
  for a frame. A plugin really missing in the new project greys once the
  page's ask is answered, which follows the open's answer at once.
- Until the page knows the project (at launch, before its first ask is
  answered) it takes whatever view comes, so if the reopen at launch swaps
  first, the reopened project's list may stand over the launch project for
  a moment. The launch project is normally empty, so nothing shows.
- If the shell swaps and the command then fails, the page keeps the old
  project and now drops the new project's views until the next open (bug 593).
  Amended by ADR 168: once the swap took place the answer is the new song.
- The swap is unchanged. Claude's words about plugins not running come from
  the session's list, which was already the new project's.
- A stopped plugin's notice (`plugin-stopped`) names no project, so a late one
  from the project left can still show its notice and Restart (bug 592).
  Amended by ADR 168: the notice names its project, and the page shows only
  one of the project it shows.
