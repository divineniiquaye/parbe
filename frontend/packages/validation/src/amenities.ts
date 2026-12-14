/*
 * The amenity catalogue shared by the admin form and the guest website. Values are the lowercase
 * `snake_case` tags stored in `properties.amenities`; labels are the words guests read.
 *
 * The API keeps accepting free-form tags (api.md §4), so an older or hand-written tag still shows
 * with a readable label. The admin offers this list so a property's amenities stay consistent.
 * Values are stored in the database: never rename or remove one. Groups and labels may change.
 */

export const MAX_AMENITIES = 200;

export const amenityGroups = [
  "Essentials",
  "Heating and cooling",
  "Power and water",
  "Kitchen and dining",
  "Bathroom",
  "Bedroom and laundry",
  "Living room",
  "Entertainment",
  "Internet and office",
  "Family",
  "Outdoors",
  "Parking and facilities",
  "Location features",
  "Wellness and leisure",
  "Services",
  "Event spaces",
  "Home safety",
  "Accessibility",
  "House rules",
] as const;

export type AmenityGroup = (typeof amenityGroups)[number];

export interface AmenityOption {
  value: string;
  label: string;
  group: AmenityGroup;
}

export const amenities: readonly AmenityOption[] = [
  // Essentials
  { value: "wifi", label: "Wi-Fi", group: "Essentials" },
  { value: "hot_water", label: "Hot water", group: "Essentials" },
  { value: "elevator", label: "Elevator", group: "Essentials" },
  { value: "self_check_in", label: "Self check-in", group: "Essentials" },
  { value: "safe", label: "In-room safe", group: "Essentials" },
  { value: "bottled_water", label: "Bottled water", group: "Essentials" },
  { value: "cleaning_supplies", label: "Cleaning supplies", group: "Essentials" },
  { value: "mosquito_repellent", label: "Mosquito repellent", group: "Essentials" },

  // Heating and cooling
  { value: "air_conditioning", label: "Air conditioning", group: "Heating and cooling" },
  { value: "heating", label: "Heating", group: "Heating and cooling" },
  { value: "ceiling_fan", label: "Ceiling fan", group: "Heating and cooling" },
  { value: "standing_fan", label: "Standing fan", group: "Heating and cooling" },
  { value: "air_purifier", label: "Air purifier", group: "Heating and cooling" },

  // Power and water
  { value: "backup_power", label: "Backup power", group: "Power and water" },
  { value: "generator", label: "Generator", group: "Power and water" },
  { value: "inverter", label: "Inverter", group: "Power and water" },
  { value: "solar_power", label: "Solar power", group: "Power and water" },
  { value: "voltage_stabiliser", label: "Voltage stabiliser", group: "Power and water" },
  { value: "water_tank", label: "Water tank", group: "Power and water" },
  { value: "backup_water_supply", label: "Backup water supply", group: "Power and water" },
  { value: "borehole_water", label: "Borehole water", group: "Power and water" },
  { value: "water_filter", label: "Water filter", group: "Power and water" },

  // Kitchen and dining
  { value: "kitchen", label: "Kitchen", group: "Kitchen and dining" },
  { value: "cooking", label: "Cooking essentials", group: "Kitchen and dining" },
  { value: "microwave", label: "Microwave", group: "Kitchen and dining" },
  { value: "fridge", label: "Refrigerator", group: "Kitchen and dining" },
  { value: "freezer", label: "Freezer", group: "Kitchen and dining" },
  { value: "oven", label: "Oven", group: "Kitchen and dining" },
  { value: "stove", label: "Stove", group: "Kitchen and dining" },
  { value: "dishwasher", label: "Dishwasher", group: "Kitchen and dining" },
  { value: "coffee_maker", label: "Coffee maker", group: "Kitchen and dining" },
  { value: "kettle", label: "Kettle", group: "Kitchen and dining" },
  { value: "toaster", label: "Toaster", group: "Kitchen and dining" },
  { value: "blender", label: "Blender", group: "Kitchen and dining" },
  { value: "dining", label: "Dining area", group: "Kitchen and dining" },
  { value: "rice_cooker", label: "Rice cooker", group: "Kitchen and dining" },
  { value: "pressure_cooker", label: "Pressure cooker", group: "Kitchen and dining" },
  { value: "pots_and_pans", label: "Pots and pans", group: "Kitchen and dining" },
  { value: "cutlery", label: "Cutlery", group: "Kitchen and dining" },
  { value: "dishes_and_glasses", label: "Dishes and glasses", group: "Kitchen and dining" },
  { value: "breakfast_bar", label: "Breakfast bar", group: "Kitchen and dining" },

  // Bathroom
  { value: "shower", label: "Shower", group: "Bathroom" },
  { value: "rain_shower", label: "Rain shower", group: "Bathroom" },
  { value: "bath", label: "Bath", group: "Bathroom" },
  { value: "toiletries", label: "Toiletries", group: "Bathroom" },
  { value: "shampoo", label: "Shampoo", group: "Bathroom" },
  { value: "conditioner", label: "Conditioner", group: "Bathroom" },
  { value: "body_soap", label: "Body soap", group: "Bathroom" },
  { value: "toilet_paper", label: "Toilet paper", group: "Bathroom" },
  { value: "towels", label: "Towels", group: "Bathroom" },
  { value: "bathrobe", label: "Bathrobe", group: "Bathroom" },
  { value: "hair_dryer", label: "Hair dryer", group: "Bathroom" },
  { value: "bidet", label: "Bidet", group: "Bathroom" },
  { value: "separate_toilet", label: "Separate toilet", group: "Bathroom" },
  { value: "private_bathroom", label: "Private bathroom", group: "Bathroom" },

  // Bedroom and laundry
  { value: "bed_linen", label: "Bed linen", group: "Bedroom and laundry" },
  { value: "extra_pillows", label: "Extra pillows and blankets", group: "Bedroom and laundry" },
  { value: "wardrobe", label: "Wardrobe", group: "Bedroom and laundry" },
  { value: "hangers", label: "Hangers", group: "Bedroom and laundry" },
  { value: "blackout_curtains", label: "Blackout curtains", group: "Bedroom and laundry" },
  { value: "mosquito_net", label: "Mosquito net", group: "Bedroom and laundry" },
  { value: "washer", label: "Washing machine", group: "Bedroom and laundry" },
  { value: "dryer", label: "Dryer", group: "Bedroom and laundry" },
  { value: "laundry_detergent", label: "Laundry detergent", group: "Bedroom and laundry" },
  { value: "iron", label: "Iron", group: "Bedroom and laundry" },
  { value: "ironing_board", label: "Ironing board", group: "Bedroom and laundry" },
  { value: "garment_steamer", label: "Garment steamer", group: "Bedroom and laundry" },
  { value: "clothes_rack", label: "Clothes rack", group: "Bedroom and laundry" },

  // Living room
  { value: "lounge", label: "Living room", group: "Living room" },
  { value: "sofa", label: "Sofa", group: "Living room" },
  { value: "sofa_bed", label: "Sofa bed", group: "Living room" },
  { value: "armchair", label: "Armchair", group: "Living room" },
  { value: "fireplace", label: "Fireplace", group: "Living room" },

  // Entertainment
  { value: "tv", label: "Television", group: "Entertainment" },
  { value: "streaming", label: "Streaming services", group: "Entertainment" },
  { value: "sound_system", label: "Sound system", group: "Entertainment" },
  { value: "game_console", label: "Game console", group: "Entertainment" },
  { value: "board_games", label: "Board games", group: "Entertainment" },
  { value: "books", label: "Books and magazines", group: "Entertainment" },
  { value: "record_player", label: "Record player", group: "Entertainment" },
  { value: "piano", label: "Piano", group: "Entertainment" },
  { value: "pool_table", label: "Pool table", group: "Entertainment" },
  { value: "ping_pong_table", label: "Ping pong table", group: "Entertainment" },

  // Internet and office
  { value: "desk", label: "Desk", group: "Internet and office" },
  { value: "workspace", label: "Workspace", group: "Internet and office" },
  { value: "printer", label: "Printer", group: "Internet and office" },
  { value: "office_chair", label: "Office chair", group: "Internet and office" },
  { value: "whiteboard", label: "Whiteboard", group: "Internet and office" },
  { value: "usb_charging", label: "USB charging ports", group: "Internet and office" },
  { value: "ethernet_connection", label: "Ethernet connection", group: "Internet and office" },

  // Family
  { value: "crib", label: "Crib", group: "Family" },
  { value: "high_chair", label: "High chair", group: "Family" },
  { value: "baby_bath", label: "Baby bath", group: "Family" },
  { value: "baby_monitor", label: "Baby monitor", group: "Family" },
  { value: "baby_gate", label: "Baby gate", group: "Family" },
  { value: "changing_table", label: "Changing table", group: "Family" },
  { value: "stroller", label: "Stroller", group: "Family" },
  { value: "childrens_toys", label: "Children's books and toys", group: "Family" },

  // Outdoors
  { value: "garden", label: "Garden", group: "Outdoors" },
  { value: "balcony", label: "Balcony", group: "Outdoors" },
  { value: "terrace", label: "Terrace", group: "Outdoors" },
  { value: "courtyard", label: "Courtyard", group: "Outdoors" },
  { value: "bbq_grill", label: "Barbecue grill", group: "Outdoors" },
  { value: "fire_pit", label: "Fire pit", group: "Outdoors" },
  { value: "outdoor_dining", label: "Outdoor dining", group: "Outdoors" },
  { value: "outdoor_furniture", label: "Outdoor furniture", group: "Outdoors" },
  { value: "outdoor_shower", label: "Outdoor shower", group: "Outdoors" },

  // Parking and facilities
  { value: "parking", label: "Parking", group: "Parking and facilities" },
  { value: "covered_parking", label: "Covered parking", group: "Parking and facilities" },
  { value: "garage", label: "Garage", group: "Parking and facilities" },
  { value: "motorbike_parking", label: "Motorbike parking", group: "Parking and facilities" },
  { value: "bike_parking", label: "Bicycle parking", group: "Parking and facilities" },
  { value: "ev_charger", label: "EV charger", group: "Parking and facilities" },
  { value: "on_site_restaurant", label: "On-site restaurant", group: "Parking and facilities" },

  // Location features
  { value: "sea_view", label: "Sea view", group: "Location features" },
  { value: "city_view", label: "City view", group: "Location features" },
  { value: "garden_view", label: "Garden view", group: "Location features" },
  { value: "mountain_view", label: "Mountain view", group: "Location features" },
  { value: "central_location", label: "Central location", group: "Location features" },
  { value: "quiet_street", label: "Quiet street", group: "Location features" },
  { value: "near_public_transport", label: "Near public transport", group: "Location features" },
  { value: "near_shops", label: "Near shops", group: "Location features" },
  { value: "near_airport", label: "Near the airport", group: "Location features" },

  // Wellness and leisure
  { value: "pool", label: "Pool", group: "Wellness and leisure" },
  { value: "shared_pool", label: "Shared pool", group: "Wellness and leisure" },
  { value: "private_pool", label: "Private pool", group: "Wellness and leisure" },
  { value: "gym", label: "Gym", group: "Wellness and leisure" },
  { value: "exercise_equipment", label: "Exercise equipment", group: "Wellness and leisure" },
  { value: "hot_tub", label: "Hot tub", group: "Wellness and leisure" },
  { value: "sauna", label: "Sauna", group: "Wellness and leisure" },
  { value: "steam_room", label: "Steam room", group: "Wellness and leisure" },
  { value: "spa", label: "Spa", group: "Wellness and leisure" },
  { value: "tennis_court", label: "Tennis court", group: "Wellness and leisure" },
  { value: "basketball_court", label: "Basketball court", group: "Wellness and leisure" },
  { value: "badminton_court", label: "Badminton court", group: "Wellness and leisure" },
  { value: "playground", label: "Playground", group: "Wellness and leisure" },
  { value: "bicycles", label: "Bicycles", group: "Wellness and leisure" },
  { value: "beach_access", label: "Beach access", group: "Wellness and leisure" },

  // Services
  { value: "housekeeping", label: "Housekeeping", group: "Services" },
  { value: "daily_housekeeping", label: "Daily housekeeping", group: "Services" },
  { value: "laundry_service", label: "Laundry service", group: "Services" },
  { value: "breakfast", label: "Breakfast", group: "Services" },
  { value: "airport_pickup", label: "Airport pickup", group: "Services" },
  { value: "concierge", label: "Concierge", group: "Services" },
  { value: "room_service", label: "Room service", group: "Services" },
  { value: "private_chef", label: "Private chef", group: "Services" },
  { value: "grocery_delivery", label: "Grocery delivery", group: "Services" },
  { value: "luggage_storage", label: "Luggage storage", group: "Services" },
  { value: "car_rental", label: "Car rental", group: "Services" },

  // Event spaces
  { value: "event_space", label: "Event space", group: "Event spaces" },
  { value: "meeting_room", label: "Meeting room", group: "Event spaces" },
  { value: "video_conferencing", label: "Video conferencing", group: "Event spaces" },
  { value: "seating", label: "Seating", group: "Event spaces" },
  { value: "tables", label: "Tables", group: "Event spaces" },
  { value: "stage", label: "Stage", group: "Event spaces" },
  { value: "lighting", label: "Event lighting", group: "Event spaces" },
  { value: "microphone", label: "Microphone", group: "Event spaces" },
  { value: "projector", label: "Projector", group: "Event spaces" },
  { value: "screen", label: "Projection screen", group: "Event spaces" },
  { value: "dance_floor", label: "Dance floor", group: "Event spaces" },
  { value: "bar", label: "Bar", group: "Event spaces" },
  { value: "catering", label: "Catering", group: "Event spaces" },
  { value: "kitchenette", label: "Kitchenette", group: "Event spaces" },
  { value: "changing_rooms", label: "Changing rooms", group: "Event spaces" },
  { value: "covered_area", label: "Covered area", group: "Event spaces" },

  // Home safety
  { value: "smoke_alarm", label: "Smoke alarm", group: "Home safety" },
  { value: "carbon_monoxide_alarm", label: "Carbon monoxide alarm", group: "Home safety" },
  { value: "fire_extinguisher", label: "Fire extinguisher", group: "Home safety" },
  { value: "first_aid_kit", label: "First aid kit", group: "Home safety" },
  { value: "security_guard", label: "Security guard", group: "Home safety" },
  { value: "security_cameras", label: "Security cameras", group: "Home safety" },
  { value: "gated_community", label: "Gated community", group: "Home safety" },
  { value: "security_gate", label: "Security gate", group: "Home safety" },
  { value: "perimeter_fence", label: "Perimeter fence", group: "Home safety" },
  { value: "electric_fence", label: "Electric fence", group: "Home safety" },
  { value: "burglar_bars", label: "Burglar bars", group: "Home safety" },
  { value: "window_screens", label: "Window screens", group: "Home safety" },
  { value: "bedroom_door_lock", label: "Bedroom door lock", group: "Home safety" },
  { value: "motion_sensor_lights", label: "Motion sensor lights", group: "Home safety" },

  // Accessibility
  { value: "wheelchair_access", label: "Wheelchair access", group: "Accessibility" },
  { value: "step_free_access", label: "Step-free access", group: "Accessibility" },
  { value: "wide_doorway", label: "Wide doorway", group: "Accessibility" },
  { value: "grab_rails", label: "Grab rails", group: "Accessibility" },
  { value: "accessible_bathroom", label: "Accessible bathroom", group: "Accessibility" },
  { value: "roll_in_shower", label: "Roll-in shower", group: "Accessibility" },
  { value: "shower_chair", label: "Shower chair", group: "Accessibility" },
  { value: "accessible_parking", label: "Accessible parking", group: "Accessibility" },

  // House rules
  { value: "pets_allowed", label: "Pets allowed", group: "House rules" },
  { value: "no_smoking", label: "No smoking", group: "House rules" },
  { value: "smoking_area", label: "Smoking area", group: "House rules" },
] as const;

const BY_VALUE = new Map(amenities.map((item) => [item.value, item]));

export function amenityOption(value: string): AmenityOption | undefined {
  return BY_VALUE.get(value.trim().toLowerCase());
}

function titleCase(value: string): string {
  return value
    .replaceAll("_", " ")
    .split(" ")
    .filter((word) => word.length > 0)
    .map((word) => `${word.charAt(0).toUpperCase()}${word.slice(1)}`)
    .join(" ");
}

export function amenityLabel(value: string): string {
  return amenityOption(value)?.label ?? titleCase(value.trim().toLowerCase());
}

export function amenitiesByGroup(): { group: AmenityGroup; items: AmenityOption[] }[] {
  return amenityGroups
    .map((group) => ({
      group,
      items: amenities.filter((item) => item.group === group),
    }))
    .filter((section) => section.items.length > 0);
}
