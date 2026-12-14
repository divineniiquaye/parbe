import { toNextJsHandler } from "better-auth/next-js";

import { auth } from "@/lib/auth";
import { forwardAuthRequest } from "@superhost/auth";

const handlers = toNextJsHandler(auth);

export const GET = (request: Request) => handlers.GET(forwardAuthRequest(request));
export const POST = (request: Request) => handlers.POST(forwardAuthRequest(request));
