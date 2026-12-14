import type { ReviewSubmitValues } from "@superhost/validation";

/*
 * The review link's two API calls (api.md §25.2). The token goes into the POST body and nowhere
 * else: neither path is ever built from a token, and neither call sets a query string. The API
 * request logs therefore never see it. `requests.test.ts` asserts exactly that.
 */

export const REVIEW_LOOKUP_PATH = "/v1/public/reviews/lookup";
export const REVIEW_SUBMIT_PATH = "/v1/public/reviews/submit";

export interface ReviewApiRequest {
  path: string;
  method: "POST";
  body: { token: string } | ReviewSubmitValues;
}

export function reviewLookupRequest(token: string): ReviewApiRequest {
  return { path: REVIEW_LOOKUP_PATH, method: "POST", body: { token } };
}

export function reviewSubmitRequest(values: ReviewSubmitValues): ReviewApiRequest {
  return { path: REVIEW_SUBMIT_PATH, method: "POST", body: values };
}
