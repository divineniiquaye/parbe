pub const ORG_NAME: &str = "Ebaar Homes";
pub const LEGACY_ORG_NAME: &str = "Coastline Stays";
pub const CURRENCY: &str = "GHS";
pub const TIMEZONE: &str = "Africa/Accra";
pub const LEGACY_EMAILS: [&str; 3] = [
    "demo@superhost.app",
    "cleaner@superhost.app",
    "fixit@superhost.app",
];
pub const SYSTEM_AUTH_ID: &str = "system:bootstrap";
pub const SYSTEM_EMAIL: &str = "system@ebaarhomes.invalid";
pub const SYSTEM_NAME: &str = "Ebaar Homes bootstrap";
pub const FROM_EMAIL: &str = "bookings@ebaarhomes.com";
pub const FROM_NAME: &str = "Ebaar Homes";
pub const SENDER_ID: &str = "EbaarHomes";

pub struct DemoUser {
    pub email: &'static str,
    pub name: &'static str,
    pub role: Option<&'static str>,
    pub phone: Option<&'static str>,
}

pub const DEMO_USERS: [DemoUser; 6] = [
    DemoUser {
        email: "owner@ebaar.example",
        name: "Ama Owner",
        role: Some("owner"),
        phone: None,
    },
    DemoUser {
        email: "manager@ebaar.example",
        name: "Kofi Manager",
        role: Some("manager"),
        phone: None,
    },
    DemoUser {
        email: "cleaner@ebaar.example",
        name: "Esi Cleaner",
        role: Some("cleaner"),
        phone: None,
    },
    DemoUser {
        email: "fixit@ebaar.example",
        name: "Yaw Fixit",
        role: Some("maintenance"),
        phone: None,
    },
    DemoUser {
        email: "guest@ebaar.example",
        name: "Guest",
        role: None,
        phone: Some("+233200000001"),
    },
    DemoUser {
        email: "support@ebaar.example",
        name: "Akua Support",
        role: Some("support"),
        phone: None,
    },
];

pub struct PropertySpec {
    pub name: &'static str,
    pub slug: Option<&'static str>,
    pub address_line1: &'static str,
    pub address_line2: &'static str,
    pub postal_code: &'static str,
    pub layout: (i16, i16, i16, i16),
    pub vault: (&'static str, &'static str, &'static str),
    pub published: bool,
    pub public_title: &'static str,
    pub public_summary: &'static str,
    pub public_description: &'static str,
    pub neighbourhood: &'static str,
    pub amenities: &'static [&'static str],
    pub house_rules: &'static str,
    pub min_nights: i16,
    pub max_nights: i16,
    pub checklist: &'static [&'static str],
}

pub const PROPERTIES: [PropertySpec; 4] = [
    PropertySpec {
        name: "Osu Garden Flat",
        slug: Some("osu-garden-flat"),
        address_line1: "18 Kofi Annan Avenue",
        address_line2: "Flat 2, rear courtyard",
        postal_code: "GA-018-2231",
        layout: (2, 1, 0, 4),
        vault: ("OsuGarden", "mango-court-42", "4821"),
        published: true,
        public_title: "Osu Garden Flat",
        public_summary: "A calm two-bedroom flat with a private garden five minutes from Oxford Street.",
        public_description: "The flat sits behind a quiet courtyard in Osu. Two bedrooms sleep four, the living room opens onto a small private garden, and the kitchen is fully equipped. Oxford Street, restaurants and the beach are a short walk away.",
        neighbourhood: "Osu",
        amenities: &["wifi", "air_conditioning", "kitchen", "washer", "garden"],
        house_rules: "No parties or events. No smoking indoors. Quiet hours after 22:00.",
        min_nights: 2,
        max_nights: 30,
        checklist: &[
            "Strip beds",
            "Wash linens",
            "Clean kitchen",
            "Restock towels",
            "Water the garden",
            "Empty bins",
            "Lock doors",
        ],
    },
    PropertySpec {
        name: "Labone Courtyard House",
        slug: Some("labone-courtyard-house"),
        address_line1: "7 Second Circular Road",
        address_line2: "",
        postal_code: "GA-037-1842",
        layout: (3, 2, 1, 6),
        vault: ("LaboneCourtyard", "baobab-shade-17", "1907"),
        published: true,
        public_title: "Labone Courtyard House",
        public_summary: "A three-bedroom house around a shaded courtyard in Labone, with a full kitchen and parking.",
        public_description: "Three bedrooms and two and a half bathrooms surround a private courtyard. The house sleeps six, has a full kitchen, a dining table for eight and secure parking for two cars. Labone's cafés and the A&C Mall are close by.",
        neighbourhood: "Labone",
        amenities: &[
            "wifi",
            "air_conditioning",
            "kitchen",
            "parking",
            "washer",
            "courtyard",
        ],
        house_rules: "No parties or events. No smoking indoors. Quiet hours after 22:00.",
        min_nights: 2,
        max_nights: 30,
        checklist: &[
            "Strip beds",
            "Wash linens",
            "Clean kitchen",
            "Clean bathrooms",
            "Sweep the courtyard",
            "Restock coffee",
            "Empty bins",
            "Lock doors",
        ],
    },
    PropertySpec {
        name: "East Legon Studio",
        slug: Some("east-legon-studio"),
        address_line1: "12 Boundary Road",
        address_line2: "Studio 4",
        postal_code: "GA-043-7710",
        layout: (1, 1, 0, 2),
        vault: ("EastLegonStudio", "hibiscus-lane-3", "5530"),
        published: true,
        public_title: "East Legon Studio",
        public_summary: "A compact studio for two in East Legon, close to the airport and Accra Mall.",
        public_description: "A bright studio with a queen bed, a kitchenette and a shower room, sleeping two. It is a short drive from Kotoka International Airport and Accra Mall, with restaurants and a supermarket within walking distance.",
        neighbourhood: "East Legon",
        amenities: &["wifi", "air_conditioning", "kitchenette", "parking"],
        house_rules: "No parties or events. No smoking indoors. Quiet hours after 22:00.",
        min_nights: 1,
        max_nights: 14,
        checklist: &[
            "Strip beds",
            "Clean kitchenette",
            "Clean bathroom",
            "Restock towels",
            "Empty bins",
            "Lock doors",
        ],
    },
    PropertySpec {
        name: "Cantonments Penthouse",
        slug: None,
        address_line1: "3 Rangoon Close",
        address_line2: "Penthouse",
        postal_code: "GA-052-1190",
        layout: (3, 3, 0, 6),
        vault: ("CantonmentsPenthouse", "rooftop-breeze-9", "7712"),
        published: false,
        public_title: "",
        public_summary: "",
        public_description: "",
        neighbourhood: "",
        amenities: &["wifi", "air_conditioning", "kitchen", "parking", "rooftop"],
        house_rules: "No parties or events. No smoking indoors. Quiet hours after 22:00.",
        min_nights: 2,
        max_nights: 30,
        checklist: &[
            "Strip beds",
            "Wash linens",
            "Clean kitchen",
            "Clean bathrooms",
            "Wipe the rooftop furniture",
            "Empty bins",
            "Lock doors",
        ],
    },
];

pub struct ListingSpec {
    pub property: usize,
    pub channel: &'static str,
    pub title: &'static str,
    pub price_minor: i64,
    pub status: &'static str,
}

pub const LISTINGS: [ListingSpec; 5] = [
    ListingSpec {
        property: 0,
        channel: "airbnb",
        title: "Osu Garden Flat on Airbnb",
        price_minor: 100_000,
        status: "active",
    },
    ListingSpec {
        property: 0,
        channel: "direct",
        title: "Osu Garden Flat (direct booking)",
        price_minor: 95_000,
        status: "active",
    },
    ListingSpec {
        property: 1,
        channel: "booking",
        title: "Labone Courtyard House on Booking.com",
        price_minor: 165_000,
        status: "active",
    },
    ListingSpec {
        property: 1,
        channel: "direct",
        title: "Labone Courtyard House (direct booking)",
        price_minor: 160_000,
        status: "active",
    },
    ListingSpec {
        property: 2,
        channel: "direct",
        title: "East Legon Studio (direct booking)",
        price_minor: 60_000,
        status: "active",
    },
];

pub const DRAFT_LISTING: ListingSpec = ListingSpec {
    property: 3,
    channel: "direct",
    title: "Cantonments Penthouse (direct booking)",
    price_minor: 220_000,
    status: "draft",
};

pub struct StaySpec {
    pub property: usize,
    pub listing: usize,
    pub status: &'static str,
    pub guest: &'static str,
    pub from: i64,
    pub to: i64,
    pub total_minor: Option<i64>,
}

pub const STAYS: [StaySpec; 15] = [
    // The finished stay: its turnover is done, with every checklist item ticked.
    StaySpec {
        property: 0,
        listing: 0,
        status: "checked_out",
        guest: "Jordan Lee",
        from: -20,
        to: -17,
        total_minor: Some(285_000),
    },
    // One check-out today at Osu, one at East Legon; one check-in today at Labone.
    StaySpec {
        property: 0,
        listing: 0,
        status: "checked_in",
        guest: "Avery Stone",
        from: -3,
        to: 0,
        total_minor: Some(285_000),
    },
    StaySpec {
        property: 2,
        listing: 4,
        status: "checked_in",
        guest: "Sam Okafor",
        from: -4,
        to: 0,
        total_minor: Some(240_000),
    },
    StaySpec {
        property: 1,
        listing: 2,
        status: "confirmed",
        guest: "Priya Shah",
        from: 0,
        to: 2,
        total_minor: Some(320_000),
    },
    StaySpec {
        property: 1,
        listing: 2,
        status: "confirmed",
        guest: "Lena Brooks",
        from: 5,
        to: 8,
        total_minor: Some(480_000),
    },
    StaySpec {
        property: 0,
        listing: 0,
        status: "confirmed",
        guest: "Marcus Bell",
        from: 3,
        to: 7,
        total_minor: Some(380_000),
    },
    StaySpec {
        property: 0,
        listing: 0,
        status: "confirmed",
        guest: "Nora Quinn",
        from: 26,
        to: 30,
        total_minor: Some(380_000),
    },
    StaySpec {
        property: 2,
        listing: 4,
        status: "tentative",
        guest: "Diego Ruiz",
        from: 6,
        to: 9,
        total_minor: None,
    },
    StaySpec {
        property: 1,
        listing: 2,
        status: "confirmed",
        guest: "Grace Kim",
        from: 12,
        to: 15,
        total_minor: Some(480_000),
    },
    StaySpec {
        property: 1,
        listing: 2,
        status: "cancelled",
        guest: "Tom Hale",
        from: -12,
        to: -9,
        total_minor: Some(480_000),
    },
    StaySpec {
        property: 1,
        listing: 2,
        status: "confirmed",
        guest: "Iris Chen",
        from: 25,
        to: 27,
        total_minor: Some(320_000),
    },
    StaySpec {
        property: 2,
        listing: 4,
        status: "confirmed",
        guest: "Owen Fox",
        from: 25,
        to: 28,
        total_minor: Some(180_000),
    },
    StaySpec {
        property: 0,
        listing: 0,
        status: "confirmed",
        guest: "Kai Walker",
        from: 33,
        to: 36,
        total_minor: Some(285_000),
    },
    StaySpec {
        property: 0,
        listing: 0,
        status: "confirmed",
        guest: "Mia Torres",
        from: 40,
        to: 45,
        total_minor: Some(475_000),
    },
    StaySpec {
        property: 2,
        listing: 4,
        status: "cancelled",
        guest: "Ben Arnold",
        from: -20,
        to: -18,
        total_minor: Some(120_000),
    },
];

pub struct WebsiteBookingSpec {
    pub property: usize,
    pub listing: usize,
    pub status: &'static str,
    pub booking_ref: &'static str,
    pub from: i64,
    pub to: i64,
    pub total_minor: i64,
    pub hold: Hold,
}

pub enum Hold {
    Confirmed,
    Live,
    Expired,
}

pub const WEBSITE_BOOKINGS: [WebsiteBookingSpec; 3] = [
    WebsiteBookingSpec {
        property: 0,
        listing: 1,
        status: "confirmed",
        booking_ref: "EB-7K3Q9P",
        from: 10,
        to: 13,
        total_minor: 285_000,
        hold: Hold::Confirmed,
    },
    WebsiteBookingSpec {
        property: 1,
        listing: 3,
        status: "tentative",
        booking_ref: "EB-P4X8M2",
        from: 20,
        to: 23,
        total_minor: 480_000,
        hold: Hold::Live,
    },
    WebsiteBookingSpec {
        property: 2,
        listing: 4,
        status: "tentative",
        booking_ref: "EB-T6R2N9",
        from: 30,
        to: 32,
        total_minor: 120_000,
        hold: Hold::Expired,
    },
];

pub const BLOCKS: [(usize, usize, i64, i64, &str); 2] = [
    (0, 1, 20, 23, "Owner stay"),
    (2, 4, 15, 17, "Repair the bathroom fan"),
];

pub struct TicketSpec {
    pub property: usize,
    pub title: &'static str,
    pub description: &'static str,
    pub priority: &'static str,
    pub status: &'static str,
    pub assignee: Assignee,
    pub vendor: &'static str,
    pub cost_minor: Option<i64>,
}

pub enum Assignee {
    Nobody,
    Fixit,
}

pub const TICKETS: [TicketSpec; 4] = [
    TicketSpec {
        property: 0,
        title: "Dishwasher leaking",
        description: "Water is pooling under the unit.",
        priority: "urgent",
        status: "open",
        assignee: Assignee::Nobody,
        vendor: "",
        cost_minor: None,
    },
    TicketSpec {
        property: 1,
        title: "Heat pump noise",
        description: "It rattles when the fan starts.",
        priority: "medium",
        status: "waiting",
        assignee: Assignee::Nobody,
        vendor: "Accra HVAC Co",
        cost_minor: Some(180_000),
    },
    TicketSpec {
        property: 2,
        title: "Air conditioner filter clogged",
        description: "The unit is weak after two days of use.",
        priority: "high",
        status: "in_progress",
        assignee: Assignee::Fixit,
        vendor: "",
        cost_minor: None,
    },
    TicketSpec {
        property: 0,
        title: "Front gate latch",
        description: "The latch does not catch.",
        priority: "low",
        status: "resolved",
        assignee: Assignee::Fixit,
        vendor: "",
        cost_minor: None,
    },
];

// ---------------------------------------------------------------------------------------------
// Expense demo data (`api.md` §33, `data-model.md` §13)
// ---------------------------------------------------------------------------------------------

pub struct ExpenseSpec {
    pub property: usize,
    pub category: &'static str,
    pub spent_days: i64,
    pub amount_minor: i64,
    pub currency: &'static str,
    pub payee: &'static str,
    pub payee_kind: &'static str,
    pub description: &'static str,
    pub period: Option<(i64, i64)>,
    pub ticket: Option<usize>,
}

pub const EXPENSES: [ExpenseSpec; 8] = [
    ExpenseSpec {
        property: 0,
        category: "electricity",
        spent_days: -12,
        amount_minor: 186_000,
        currency: CURRENCY,
        payee: "Northside Power",
        payee_kind: "vendor",
        description: "Prepaid meter top-up",
        period: Some((-40, -11)),
        ticket: None,
    },
    ExpenseSpec {
        property: 0,
        category: "water",
        spent_days: -9,
        amount_minor: 42_500,
        currency: CURRENCY,
        payee: "Lagoon Water Board",
        payee_kind: "vendor",
        description: "Monthly water bill",
        period: Some((-40, -11)),
        ticket: None,
    },
    ExpenseSpec {
        property: 1,
        category: "internet",
        spent_days: -20,
        amount_minor: 29_900,
        currency: CURRENCY,
        payee: "Metro Fibre Ltd",
        payee_kind: "vendor",
        description: "Fibre plan",
        period: Some((-30, -1)),
        ticket: None,
    },
    ExpenseSpec {
        property: 0,
        category: "plumbing",
        spent_days: -6,
        amount_minor: 64_000,
        currency: CURRENCY,
        payee: "Sunrise Plumbing Ltd",
        payee_kind: "vendor",
        description: "Dishwasher drain replaced",
        period: None,
        ticket: Some(0),
    },
    ExpenseSpec {
        property: 1,
        category: "bulb_replacement",
        spent_days: -4,
        amount_minor: 3_500,
        currency: CURRENCY,
        payee: "Bright Lights Shop",
        payee_kind: "vendor",
        description: "Four bulbs for the hallway",
        period: None,
        ticket: None,
    },
    ExpenseSpec {
        property: 0,
        category: "cleaning_supplies",
        spent_days: -3,
        amount_minor: 18_000,
        currency: CURRENCY,
        payee: "Corner Mart",
        payee_kind: "vendor",
        description: "Cleaning supplies for turnovers",
        period: None,
        ticket: None,
    },
    ExpenseSpec {
        property: 2,
        category: "furniture",
        spent_days: -15,
        amount_minor: 120_000,
        currency: CURRENCY,
        payee: "Furniture Works",
        payee_kind: "vendor",
        description: "Two beds for the one-bedroom",
        period: None,
        ticket: None,
    },
    ExpenseSpec {
        property: 1,
        category: "linens",
        spent_days: -8,
        amount_minor: 9_500,
        currency: "USD",
        payee: "Linen House",
        payee_kind: "vendor",
        description: "Towels and sheets",
        period: None,
        ticket: None,
    },
];

// ---------------------------------------------------------------------------------------------
// Guest engagement demo data (`data-model.md` §10.11, `development-plan.md` §14.9)
// ---------------------------------------------------------------------------------------------

pub struct BotAnswerSpec {
    pub question: &'static str,
    pub answer: &'static str,
}

pub const BOT_ANSWERS: [BotAnswerSpec; 6] = [
    BotAnswerSpec {
        question: "How do I book?",
        answer: "Choose an apartment or space, pick your dates and send a request. We reply within 24 hours. Once we confirm, you pay securely online from your booking page.",
    },
    BotAnswerSpec {
        question: "How do I pay?",
        answer: "After we confirm your request, you pay by card or mobile money through Paystack from your booking page. We do not take payment before we confirm.",
    },
    BotAnswerSpec {
        question: "What are check-in and check-out times?",
        answer: "Each home shows its check-in and check-out times on its page. You choose your arrival and departure times within those hours when you send a request.",
    },
    BotAnswerSpec {
        question: "Can I cancel?",
        answer: "You can cancel a request from your booking page until we confirm it. For a confirmed booking, read our refund policy or ask us here.",
    },
    BotAnswerSpec {
        question: "Can you arrange airport pickup or other services?",
        answer: "We can arrange some services on request, subject to availability. See Guest experiences and services, or ask us here.",
    },
    BotAnswerSpec {
        question: "Do you take corporate or long stays?",
        answer: "Tell us your dates, the number of guests and what you need on the Corporate and extended stays page, or ask us here, and we will check what we can offer.",
    },
];

pub struct CannedReplySpec {
    pub title: &'static str,
    pub body: &'static str,
}

pub const CANNED_REPLIES: [CannedReplySpec; 3] = [
    CannedReplySpec {
        title: "Thanks for your message",
        body: "Thanks for writing to us. A member of the Ebaar Homes team will reply here.",
    },
    CannedReplySpec {
        title: "Check-in details",
        body: "The home's page shows its check-in and check-out times. Your booking page has the details for your stay.",
    },
    CannedReplySpec {
        title: "Payment link",
        body: "After we confirm your request, the payment link appears on your booking page. You pay by card or mobile money through Paystack.",
    },
];

// One seeded conversation.
// The token is a seed-only string whose `sha256` becomes the browser hash; the raw value is never
// stored, logged or returned (`data-model.md` §10.1.3).
pub struct ChatSpec {
    pub token: &'static str,
    pub contact_name: &'static str,
    pub contact_email: &'static str,
    pub first_page: &'static str,
    pub state: ChatState,
}

pub enum ChatState {
    Waiting,
    Answered,
    Closed,
}

pub const CHATS: [ChatSpec; 3] = [
    ChatSpec {
        token: "seed-chat-waiting",
        contact_name: "Waiting visitor",
        contact_email: "waiting.visitor@ebaar.example",
        first_page: "/homes/osu-garden-flat",
        state: ChatState::Waiting,
    },
    ChatSpec {
        token: "seed-chat-answered",
        contact_name: "Answered visitor",
        contact_email: "answered.visitor@ebaar.example",
        first_page: "/homes/labone-courtyard-house",
        state: ChatState::Answered,
    },
    ChatSpec {
        token: "seed-chat-closed",
        contact_name: "Closed visitor",
        contact_email: "closed.visitor@ebaar.example",
        first_page: "/contact",
        state: ChatState::Closed,
    },
];

pub struct ReviewSpec {
    pub property: usize,
    pub listing: usize,
    pub website: bool,
    pub booking_ref: &'static str,
    pub guest_name: &'static str,
    pub guest_email: &'static str,
    pub display_name: &'static str,
    pub from: i64,
    pub to: i64,
    pub total_minor: i64,
    pub scores: [i16; 6],
    pub comment: &'static str,
    pub hidden_reason: Option<&'static str>,
}

pub const REVIEWS: [ReviewSpec; 6] = [
    ReviewSpec {
        property: 0,
        listing: 0,
        website: false,
        booking_ref: "",
        guest_name: "Adjoa Mensah",
        guest_email: "adjoa@ebaar.example",
        display_name: "Adjoa",
        from: -70,
        to: -67,
        total_minor: 285_000,
        scores: [5, 5, 5, 5, 5, 5],
        comment: "The flat was spotless and the garden was a quiet place to sit after a day in Osu. Check-in was simple.",
        hidden_reason: None,
    },
    ReviewSpec {
        property: 0,
        listing: 0,
        website: false,
        booking_ref: "",
        guest_name: "Kwame Boateng",
        guest_email: "kwame@ebaar.example",
        display_name: "Kwame",
        from: -62,
        to: -59,
        total_minor: 285_000,
        scores: [5, 5, 5, 4, 5, 5],
        comment: "Exactly as described, and the kitchen had everything we needed for a week.",
        hidden_reason: None,
    },
    ReviewSpec {
        property: 0,
        listing: 0,
        website: false,
        booking_ref: "",
        guest_name: "Nadia Owusu",
        guest_email: "nadia@ebaar.example",
        display_name: "Nadia",
        from: -52,
        to: -49,
        total_minor: 285_000,
        scores: [4, 4, 4, 4, 4, 4],
        comment: "Comfortable stay in a good location. The bedroom facing the courtyard was very quiet.",
        hidden_reason: None,
    },
    ReviewSpec {
        property: 0,
        listing: 1,
        website: true,
        booking_ref: "EB-R2H8W4",
        guest_name: "Guest",
        guest_email: "guest@ebaar.example",
        display_name: "Guest",
        from: -16,
        to: -14,
        total_minor: 190_000,
        scores: [5, 5, 5, 5, 5, 5],
        comment: "A calm base for our first days in Accra. The team answered our questions before arrival.",
        hidden_reason: None,
    },
    ReviewSpec {
        property: 0,
        listing: 0,
        website: false,
        booking_ref: "",
        guest_name: "Kojo Antwi",
        guest_email: "kojo@ebaar.example",
        display_name: "Kojo",
        from: -38,
        to: -35,
        total_minor: 285_000,
        scores: [2, 3, 2, 2, 3, 2],
        comment: "The water pressure was low during our stay.",
        hidden_reason: Some(
            "The guest asked us to take the review down after the issue was fixed.",
        ),
    },
    ReviewSpec {
        property: 1,
        listing: 2,
        website: false,
        booking_ref: "",
        guest_name: "Efua Sarpong",
        guest_email: "efua@ebaar.example",
        display_name: "Efua",
        from: -65,
        to: -62,
        total_minor: 480_000,
        scores: [5, 5, 5, 5, 5, 5],
        comment: "Spacious house, a lovely courtyard and easy parking. We would stay again.",
        hidden_reason: None,
    },
];

pub struct DemoStaySpec {
    pub property: usize,
    pub listing: usize,
    pub status: &'static str,
    pub guest_name: &'static str,
    pub guest_email: &'static str,
    pub guest_phone: Option<&'static str>,
    pub from: i64,
    pub to: i64,
    pub total_minor: i64,
    pub checked_in_hours_ago: Option<i64>,
    pub checked_out_hours_ago: Option<i64>,
}

pub const AUTO_REVIEW_STAY: DemoStaySpec = DemoStaySpec {
    property: 1,
    listing: 2,
    status: "checked_out",
    guest_name: "Akosua Darko",
    guest_email: "akosua.auto@ebaar.example",
    guest_phone: None,
    from: -3,
    to: 0,
    total_minor: 480_000,
    checked_in_hours_ago: None,
    checked_out_hours_ago: Some(3),
};

pub const MANUAL_REQUEST_STAY: DemoStaySpec = DemoStaySpec {
    property: 0,
    listing: 0,
    status: "checked_in",
    guest_name: "Yaa Asantewaa",
    guest_email: "yaa.manual@ebaar.example",
    guest_phone: None,
    from: 0,
    to: 3,
    total_minor: 285_000,
    checked_in_hours_ago: Some(1),
    checked_out_hours_ago: None,
};

pub const SUSPENDED_CONTACT_STAY: DemoStaySpec = DemoStaySpec {
    property: 2,
    listing: 4,
    status: "confirmed",
    guest_name: "Kofi Mensah",
    guest_email: "suspended.contact@ebaar.example",
    guest_phone: Some("+233200000777"),
    from: 11,
    to: 14,
    total_minor: 180_000,
    checked_in_hours_ago: None,
    checked_out_hours_ago: None,
};

pub struct DemoBookingSpec {
    pub property: usize,
    pub listing: usize,
    pub booking_ref: &'static str,
    pub status: &'static str,
    pub payment_status: &'static str,
    pub guest_name: &'static str,
    pub guest_email: &'static str,
    pub guest_phone: Option<&'static str>,
    pub link_guest: bool,
    pub from: i64,
    pub to: i64,
    pub total_minor: i64,
    pub confirmed_hours_ago: Option<i64>,
    pub paid_hours_ago: Option<i64>,
}

pub const BANNED_BOOKING: DemoBookingSpec = DemoBookingSpec {
    property: 0,
    listing: 1,
    booking_ref: "EB-B8N4K2",
    status: "confirmed",
    payment_status: "awaiting_payment",
    guest_name: "Nana Adjei",
    guest_email: "banned.contact@ebaar.example",
    guest_phone: Some("+233200000888"),
    link_guest: false,
    from: 15,
    to: 18,
    total_minor: 285_000,
    confirmed_hours_ago: Some(48),
    paid_hours_ago: None,
};

pub const PAID_BOOKING: DemoBookingSpec = DemoBookingSpec {
    property: 1,
    listing: 3,
    booking_ref: "EB-P9M4Q2",
    status: "confirmed",
    payment_status: "paid",
    guest_name: "Guest",
    guest_email: "guest@ebaar.example",
    guest_phone: Some("+233200000001"),
    link_guest: true,
    from: 15,
    to: 18,
    total_minor: 480_000,
    confirmed_hours_ago: Some(96),
    paid_hours_ago: Some(72),
};

pub const PAID_ATTEMPT_REFERENCE: &str = "PAY-EB-P9M4Q2-DEMO0001";
pub const PAID_ATTEMPT_AMOUNT_MINOR: i64 = 480_000;
pub const PAID_ATTEMPT_PROVIDER_ID: i64 = 910_000_001;
pub const PROCESSED_REFUND_ID: i64 = 900_000_101;
pub const PROCESSED_REFUND_MINOR: i64 = 50_000;
pub const PENDING_REFUND_ID: i64 = 900_000_102;
pub const PENDING_REFUND_MINOR: i64 = 25_000;

pub struct PaymentAttemptSpec {
    pub reference: &'static str,
    pub status: &'static str,
    pub amount_minor: i64,
    pub created_minutes_ago: i64,
    pub paid_minutes_ago: Option<i64>,
}

pub const PAYMENT_ATTEMPTS: [PaymentAttemptSpec; 4] = [
    PaymentAttemptSpec {
        reference: PAID_ATTEMPT_REFERENCE,
        status: "paid",
        amount_minor: PAID_ATTEMPT_AMOUNT_MINOR,
        created_minutes_ago: 5_760,
        paid_minutes_ago: Some(4_320),
    },
    PaymentAttemptSpec {
        reference: "PAY-EB-P9M4Q2-DEMO0002",
        status: "failed",
        amount_minor: PAID_ATTEMPT_AMOUNT_MINOR,
        created_minutes_ago: 3_000,
        paid_minutes_ago: None,
    },
    PaymentAttemptSpec {
        reference: "PAY-EB-P9M4Q2-DEMO0003",
        status: "abandoned",
        amount_minor: PAID_ATTEMPT_AMOUNT_MINOR,
        created_minutes_ago: 1_560,
        paid_minutes_ago: None,
    },
    PaymentAttemptSpec {
        reference: "PAY-EB-P9M4Q2-DEMO0004",
        status: "initialized",
        amount_minor: PAID_ATTEMPT_AMOUNT_MINOR,
        created_minutes_ago: 10,
        paid_minutes_ago: None,
    },
];

pub struct AnalyticsPathSpec {
    pub path: &'static str,
    pub property: Option<usize>,
}

pub const ANALYTICS_PATHS: [AnalyticsPathSpec; 10] = [
    AnalyticsPathSpec {
        path: "/",
        property: None,
    },
    AnalyticsPathSpec {
        path: "/homes",
        property: None,
    },
    AnalyticsPathSpec {
        path: "/homes/osu-garden-flat",
        property: Some(0),
    },
    AnalyticsPathSpec {
        path: "/homes/labone-courtyard-house",
        property: Some(1),
    },
    AnalyticsPathSpec {
        path: "/homes/east-legon-studio",
        property: Some(2),
    },
    AnalyticsPathSpec {
        path: "/homes/osu-garden-flat/book",
        property: Some(0),
    },
    AnalyticsPathSpec {
        path: "/about",
        property: None,
    },
    AnalyticsPathSpec {
        path: "/experiences",
        property: None,
    },
    AnalyticsPathSpec {
        path: "/corporate",
        property: None,
    },
    AnalyticsPathSpec {
        path: "/contact",
        property: None,
    },
];

pub const ANALYTICS_REFERRERS: [Option<&str>; 4] = [
    Some("google.com"),
    Some("instagram.com"),
    Some("bing.com"),
    None,
];
pub const ANALYTICS_COUNTRIES: [Option<&str>; 5] =
    [Some("GH"), Some("GB"), Some("US"), Some("NG"), Some("DE")];
pub const ANALYTICS_DEVICES: [&str; 3] = ["mobile", "desktop", "tablet"];
pub const ANALYTICS_DAYS: i64 = 30;
