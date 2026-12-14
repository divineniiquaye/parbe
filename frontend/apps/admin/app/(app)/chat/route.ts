import { movedPermanently, redirectTarget } from "@/features/messages";

export function GET(request: Request): Response {
  return movedPermanently(redirectTarget("/messages", new URL(request.url).search));
}
