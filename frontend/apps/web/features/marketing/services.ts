import {
  Cake,
  Car,
  ChefHat,
  Flower2,
  Heart,
  type LucideIcon,
  Map,
  Plane,
  Shirt,
  ShoppingBasket,
  Sparkles,
} from "lucide-react";

/*
 * The experiences catalogue (design-tokens.md §8.3): the titles, one-liners and icons shown by the
 * featured carousel and used by the contact prefill. Services are on request and subject to
 * availability, and no price appears here (the owner has not set one).
 */

export interface GuestService {
  slug: string;
  title: string;
  line: string;
  icon: LucideIcon;
}

export const guestServices: readonly GuestService[] = [
  {
    slug: "airport-transfer",
    title: "Airport pickup and drop-off",
    line: "A driver to meet you on arrival or take you to your flight.",
    icon: Plane,
  },
  {
    slug: "transport",
    title: "Private transportation and car rentals",
    line: "A car with a driver for the day, or a car to drive yourself during your stay.",
    icon: Car,
  },
  {
    slug: "private-chef",
    title: "Private chef and catering",
    line: "A chef to cook in your apartment, or catering for a gathering in one of our spaces.",
    icon: ChefHat,
  },
  {
    slug: "groceries",
    title: "Grocery shopping and pre-arrival stocking",
    line: "Your kitchen stocked before you arrive, from a list you send us.",
    icon: ShoppingBasket,
  },
  {
    slug: "wellness",
    title: "Spa and wellness",
    line: "Massage and wellness treatments, arranged at your apartment or nearby.",
    icon: Flower2,
  },
  {
    slug: "housekeeping",
    title: "Additional housekeeping and laundry",
    line: "Extra cleaning during your stay, and laundry.",
    icon: Shirt,
  },
  {
    slug: "tours",
    title: "Guided tours and cultural experiences",
    line: "Guided visits in and around Accra.",
    icon: Map,
  },
  {
    slug: "romantic",
    title: "Romantic getaway packages",
    line: "Flowers, a set table or a private dinner, arranged for your stay.",
    icon: Heart,
  },
  {
    slug: "celebrations",
    title: "Birthday and anniversary packages",
    line: "Decorations, a cake or a meal to mark the day.",
    icon: Cake,
  },
  {
    slug: "bridal",
    title: "Bridal and groom preparation packages",
    line: "A calm place to get ready, with the services you ask for on the day.",
    icon: Sparkles,
  },
];
