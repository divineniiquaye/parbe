import { formatInstant } from "@/lib/dates";
import { MonoLabel } from "@superhost/ui";
import type { Comment } from "@superhost/validation";

export function CommentThread({ comments, timeZone }: { comments: Comment[]; timeZone: string }) {
  if (comments.length === 0) {
    return (
      <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
        No comments yet. Post an update so the next person knows where this stands.
      </p>
    );
  }
  return (
    <ol className="m-0 flex list-none flex-col gap-4 p-0">
      {comments.map((comment) => (
        <li
          key={comment.id}
          className="flex flex-col gap-2 border-t border-mortar pt-4 first:border-t-0 first:pt-0"
        >
          <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
            <span className="font-sans text-body-sm font-medium text-ink">
              {comment.author.name}
            </span>
            <MonoLabel>{formatInstant(comment.createdAt, timeZone)}</MonoLabel>
          </div>
          <p className="m-0 whitespace-pre-line break-words font-sans text-body text-ink [overflow-wrap:anywhere]">
            {comment.body}
          </p>
        </li>
      ))}
    </ol>
  );
}
