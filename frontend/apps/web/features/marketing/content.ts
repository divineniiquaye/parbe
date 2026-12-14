/*
 * Homepage and marketing copy (design-tokens.md §1 voice, §6.1 outline). The product is a private,
 * design-led apartment in Accra with the care of a hosted stay: warm, specific and quietly
 * confident. No exclamation marks, no emoji, no promise the product does not keep.
 */

export const siteDescription =
  "Luxury serviced apartments and bookable spaces in Accra — private, design-led and hosted directly by Ebaar Homes.";

/*
 * Header menu (design-tokens.md §8.1). The centre pill shows from xl; `more` is its trigger's
 * menu; `groups` is the grouped menu below xl.
 */
export const nav = {
  pill: [
    { href: "/homes", label: "Apartments" },
    { href: "/spaces", label: "Spaces" },
    { href: "/experiences", label: "Experiences" },
    { href: "/about", label: "About" },
  ],
  more: {
    label: "More",
    links: [
      { href: "/#how", label: "How it works" },
      { href: "/#faq", label: "FAQ" },
      { href: "/contact", label: "Contact" },
    ],
  },
  groups: [
    {
      label: "STAY",
      links: [
        { href: "/homes", label: "Apartments" },
        { href: "/spaces", label: "Spaces" },
      ],
    },
    {
      label: "EBAAR HOMES",
      links: [
        { href: "/about", label: "About Ebaar Homes" },
        { href: "/experiences", label: "Experiences and services" },
      ],
    },
    {
      label: "HELP",
      links: [
        { href: "/#how", label: "How it works" },
        { href: "/#faq", label: "FAQ" },
        { href: "/contact", label: "Contact" },
      ],
    },
  ],
} as const;

export const aboutPage = {
  meta: {
    title: "About Ebaar Homes — Ebaar Homes",
    description:
      "Ebaar Homes Limited runs short-let apartments and bookable spaces in Accra, booked direct with the team that looks after them.",
  },
  hero: {
    label: "01 / ABOUT EBAAR HOMES",
    title: "HOMES WE RUN OURSELVES.",
    intro:
      "Ebaar Homes Limited runs short-let apartments and bookable spaces in Accra. Every home on this website is run by our own team, so the people you book with are the people who look after your stay.",
  },
  what: {
    label: "02 / WHAT WE DO",
    items: [
      {
        n: "01",
        title: "APARTMENTS",
        body: "Furnished apartments for short and longer stays, each with its own photos, house rules and live calendar.",
      },
      {
        n: "02",
        title: "SPACES",
        body: "Spaces you can book for a day or an event, shown with their capacity and access hours.",
      },
      {
        n: "03",
        title: "ONE TEAM",
        body: "One team answers your request, confirms your dates and is there to help during your stay.",
      },
    ],
  },
  how: {
    label: "03 / HOW WE WORK",
    title: "Plain and direct.",
    items: [
      "The dates you see are the dates we have. Our calendar is the one we use to run the homes.",
      "You send a request first. We reply within 24 hours, then you pay securely online.",
      "You can reach us through the contact page or the chat on this site.",
    ],
  },
  cta: {
    title: "FIND YOUR STAY.",
    primary: { href: "/homes", label: "See apartments" },
    secondary: { href: "/contact", label: "Talk to us" },
  },
} as const;

export const experiencesPage = {
  meta: {
    title: "Guest experiences and services — Ebaar Homes",
    description:
      "Services and experiences we can arrange for your stay in Accra, on request and subject to availability.",
  },
  hero: {
    label: "01 / EXPERIENCES AND SERVICES",
    title: "MORE THAN A PLACE TO STAY.",
    intro:
      "We can arrange services and experiences for your stay. Every service is on request and subject to availability. Tell us what you need, and we confirm what is possible and its price before anything is booked.",
  },
  featured: {
    label: "02 / SIGNATURE EXPERIENCES",
    intro: "A few of the services we arrange, on request and subject to availability.",
    tag: "ON REQUEST",
    askLabel: "Ask about this",
    previous: "Previous experience",
    next: "Next experience",
  },
  plan: {
    label: "03 / PLAN YOUR STAY",
    title: "TELL US THE PLAN.",
    body: "Tell us the dates, the people and what you have in mind. We check what is possible and come back with the price before anything is booked.",
    cta: {
      href: "/contact?subject=Guest%20experiences%20and%20services",
      label: "Send an enquiry",
    },
    steps: [
      { n: "1", body: "Tell us the service, your dates and how many people." },
      { n: "2", body: "We check availability and tell you the price." },
      { n: "3", body: "You decide. Nothing is booked or charged until you say yes." },
    ],
  },
} as const;

export const hero = {
  label: "01 / EBAAR HOMES",
  headline: ["APARTMENTS", "THAT FEEL", "LIKE HOME."],
  sub: "Private, design-led apartments in Accra — beautifully furnished, effortlessly convenient and cared for by the people who host you.",
  photoPlaceholder: "Our first apartment is being photographed.",
} as const;

export const homesSection = {
  label: "02 / Our apartments",
  title: "APARTMENTS IN ACCRA.",
  intro: "Private, design-led stays in the city's most sought-after neighbourhoods.",
  seeAll: "See all apartments",
  empty: "Our apartments are being photographed. Check back soon, or contact us.",
} as const;

export const spacesSection = {
  label: "03 / Our spaces",
  title: "SPACES FOR THE OCCASION.",
  intro: "A pool, a garden, a room for the event — booked directly with the team that prepares it.",
  seeAll: "See all spaces",
  empty: "Our bookable spaces are being prepared. Check back soon, or contact us.",
} as const;

export const whyDirect = {
  label: "04 / The Ebaar difference",
  title: "HOTEL COMFORT. APARTMENT FREEDOM.",
  items: [
    {
      n: "01",
      title: "YOUR OWN SPACE",
      body: "A private, fully furnished apartment with a living room, a real kitchen and room to settle in.",
    },
    {
      n: "02",
      title: "A REAL CALENDAR",
      body: "The dates you see are the dates we have. No double bookings, no surprises.",
    },
    {
      n: "03",
      title: "THE DIRECT LINE",
      body: "Book with the people who host you. One team to call before, during and after your stay.",
    },
  ],
} as const;

export const how = {
  label: "05 / How it works",
  title: "EFFORTLESS FROM THE FIRST CLICK.",
  steps: [
    {
      n: "1",
      title: "CHOOSE YOUR APARTMENT",
      body: "Pick your dates and the apartment that suits the trip. Nights already taken are greyed out.",
    },
    {
      n: "2",
      title: "SEND YOUR REQUEST",
      body: "Tell us who is coming and anything we should prepare. No card needed yet.",
    },
    {
      n: "3",
      title: "CONFIRM AND PAY SECURELY",
      body: "We reply within 24 hours. Once confirmed, pay by card or mobile money on your booking page.",
    },
  ],
} as const;

export const faq = {
  label: "06 / FAQ",
  title: "GOOD TO KNOW.",
  items: [
    {
      q: "How do I pay?",
      a: "Once we confirm your apartment, you pay securely by card or mobile money on your booking page through Paystack.",
    },
    {
      q: "Is this a hotel?",
      a: "No. You get a private apartment with the care of a hosted stay: prepared before you arrive, with a direct line to the team.",
    },
    {
      q: "Can I book a pool or an event space?",
      a: "Yes. Alongside the apartments, we list bookable spaces such as a pool, garden or event room. Pick the space and dates, send a request, and pay once we confirm.",
    },
    {
      q: "Can I sign in with my phone?",
      a: "Yes. Ghana numbers can sign in with a code by SMS. Any number can use an email code, and a password works too.",
    },
    {
      q: "What are the check-in and check-out times?",
      a: "Each apartment lists its own times on its page. We meet you at the door, so tell us when you expect to arrive.",
    },
    {
      q: "Can I cancel or get a refund?",
      a: "You can cancel a request any time before we confirm it. Refunds before check-in are full; after check-in, read our refund policy and write to us with the details.",
    },
    {
      q: "Is the price per night final?",
      a: "Yes. The nightly price is the cost of the stay, and we show the full total before you send a request. We add no service fee.",
    },
    {
      q: "Do you allow parties or pets?",
      a: "Each apartment has its own house rules, shown on its page. Ask us before you book if you are unsure.",
    },
    {
      q: "How do I reach you during the stay?",
      a: "Use the contact details below. The same people answer before, during and after your stay.",
    },
  ],
} as const;

export const contact = {
  label: "07 / Contact",
  title: "PLAN YOUR STAY.",
  body: "Tell us the dates, the apartment or the occasion. We will help you choose and make the stay feel effortless.",
  hours: "We answer every day, 08:00 to 20:00, Ghana time.",
} as const;

export const finalCta = {
  title: "YOUR APARTMENT IS WAITING.",
  cta: "Book now",
} as const;

export const footer = {
  tagline:
    "Luxury serviced apartments and bookable spaces in Accra, hosted directly by the people who care for them.",
  columns: [
    {
      title: "Explore",
      links: [
        { href: "/homes", label: "Apartments" },
        { href: "/spaces", label: "Spaces" },
        { href: "/experiences", label: "Experiences and services" },
        { href: "/#how", label: "How it works" },
        { href: "/#faq", label: "FAQ" },
      ],
    },
    {
      title: "Your stay",
      links: [
        { href: "/bookings", label: "My bookings" },
        { href: "/account", label: "Account" },
        { href: "/sign-in", label: "Sign in" },
      ],
    },
    {
      title: "Company",
      links: [
        { href: "/about", label: "About Ebaar Homes" },
        { href: "/contact", label: "Contact us" },
        { href: "/refund-policy", label: "Refund policy" },
        { href: "/privacy", label: "Privacy" },
        { href: "/terms", label: "Terms" },
      ],
    },
  ],
  copyright: "\u00a9 2026 Ebaar Homes Limited",
} as const;
