import { z } from "zod";

/* Sign-in, sign-up and email-code inputs. Shared by the forms (client) and the actions (server). */

const email = z
  .email("Enter an email address, such as you@example.com.")
  .max(254, "Use at most 254 characters.");

export const signInSchema = z.object({
  email,
  password: z.string().min(1, "Enter your password.").max(128, "Use at most 128 characters."),
  next: z.string().max(512).optional(),
});

export const signUpSchema = z.object({
  name: z.string().trim().min(1, "Enter your name.").max(120, "Use at most 120 characters."),
  email,
  password: z
    .string()
    .min(10, "Use at least 10 characters.")
    .max(128, "Use at most 128 characters."),
});

const code = z
  .string()
  .trim()
  .regex(/^\d{6}$/, "Enter the six-digit code.");

export const verifyEmailSchema = z.object({ email, code });
export const resendCodeSchema = z.object({ email });

export const deviceCodeSchema = z.object({ code });

export type SignInValues = z.infer<typeof signInSchema>;
export type DeviceCodeValues = z.infer<typeof deviceCodeSchema>;
export type SignUpValues = z.infer<typeof signUpSchema>;
export type VerifyEmailValues = z.infer<typeof verifyEmailSchema>;
