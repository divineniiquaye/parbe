import { z } from "zod";

/*
 * Guest auth inputs. The limits mirror Better Auth's configuration (development-plan §13.3) and the
 * admin app's `features/auth/schema.ts`, so a guest sees the same rule before and after the call.
 */

const email = z
  .email("Enter an email address, such as you@example.com.")
  .max(254, "Use at most 254 characters.");

const name = z.string().trim().min(1, "Enter your name.").max(120, "Use at most 120 characters.");

const password = z
  .string()
  .min(10, "Use at least 10 characters.")
  .max(128, "Use at most 128 characters.");

const code = z.string().regex(/^\d{6}$/, "Enter all six digits.");

export const signInSchema = z.object({
  email,
  password: z.string().min(1, "Enter your password.").max(128, "Use at most 128 characters."),
});

export const signUpSchema = z.object({ name, email, password });

export const emailCodeRequestSchema = z.object({
  name: z.string().trim().max(120, "Use at most 120 characters.").optional(),
  email,
});

export const verifyCodeSchema = z.object({ code });

export const resetPasswordSchema = z
  .object({ password, confirm: z.string().min(1, "Repeat the new password.") })
  .refine((values) => values.password === values.confirm, {
    message: "The two passwords are different.",
    path: ["confirm"],
  });

export type SignInValues = z.infer<typeof signInSchema>;
export type SignUpValues = z.infer<typeof signUpSchema>;
export type EmailCodeRequestValues = z.infer<typeof emailCodeRequestSchema>;
export type VerifyCodeValues = z.infer<typeof verifyCodeSchema>;
export type ResetPasswordValues = z.infer<typeof resetPasswordSchema>;
