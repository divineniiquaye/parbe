import { movedPermanently, redirectTarget } from "@/features/messages";

export function GET(request: Request): Response {
  return movedPermanently(redirectTarget("/messages/settings", new URL(request.url).search));
}
