/*
 * Public API of the guest auth feature. It is safe to import from a client component: the
 * capability fetch is server-only and lives in `./capabilities`, which pages import directly.
 */
export { AFTER_SIGN_IN, safeNextPath } from "./next-path";
export { authPath } from "./urls";
export type { AuthCapabilities } from "./types";

export { AuthIntro } from "./components/auth-intro";
export { SignInForm } from "./components/sign-in-form";
export { SignUpForm } from "./components/sign-up-form";
export { VerifyEmailForm } from "./components/verify-email-form";
export { ForgotPasswordForm } from "./components/forgot-password-form";
export { InlineLink } from "./components/inline-link";
