import { movedPermanently, redirectTarget } from "@/features/messages";

export async function GET(
  request: Request,
  { params }: { params: Promise<{ id: string }> },
): Promise<Response> {
  const { id } = await params;
  const target = `/messages/chat/${encodeURIComponent(id)}`;
  return movedPermanently(redirectTarget(target, new URL(request.url).search));
}
