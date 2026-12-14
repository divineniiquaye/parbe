/*
 * First-party, cookie-free visit counting (`data-model.md` §10.9, `api.md` §27). The public API is
 * the beacon component for `(site)/layout.tsx` and the route handler for `POST /api/visit`; the
 * pure pieces are exported for the node tests.
 */

export { VisitBeacon } from "./components/visit-beacon";
export { VISIT_ENDPOINT, prefersNoTracking, sendVisitBeacon, visitBeaconPayload } from "./beacon";
export {
  VISIT_BODY_LIMIT_BYTES,
  VISIT_PATH_MAX,
  VISIT_REFERRER_MAX,
  VISIT_TIMEOUT_MS,
  VISIT_USER_AGENT_MAX,
} from "./limits";
export { OTHER_PATH, normaliseVisitPath } from "./path";
export { handleVisit, type PageViewEvent, type VisitDependencies } from "./visit";
