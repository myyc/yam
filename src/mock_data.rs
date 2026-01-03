use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum ChatType {
    Private,
    Group { member_count: u32 },
    Channel { subscriber_count: u32 },
}

#[derive(Clone, Debug)]
pub struct Chat {
    pub id: u32,
    pub name: String,
    pub chat_type: ChatType,
    pub avatar_color: &'static str,
    pub unread_count: u32,
    pub is_muted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MessageStatus {
    Sending,
    Sent,
    Delivered,
    Read,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub id: u32,
    pub sender: String,
    pub text: String,
    pub is_outgoing: bool,
    pub time: String,
    pub status: MessageStatus,
}

pub fn get_chats() -> Vec<Chat> {
    vec![
        Chat {
            id: 1,
            name: "Alice Wonderland".to_string(),
            chat_type: ChatType::Private,
            avatar_color: "#e66100",
            unread_count: 2,
            is_muted: false,
        },
        Chat {
            id: 2,
            name: "Bob the Builder".to_string(),
            chat_type: ChatType::Private,
            avatar_color: "#5e5c64",
            unread_count: 0,
            is_muted: false,
        },
        Chat {
            id: 3,
            name: "Schrödinger's Cat".to_string(),
            chat_type: ChatType::Private,
            avatar_color: "#9141ac",
            unread_count: 1, // Or is it 0? We won't know until we look
            is_muted: false,
        },
        Chat {
            id: 4,
            name: "GNOME Enthusiasts".to_string(),
            chat_type: ChatType::Group { member_count: 42 },
            avatar_color: "#3584e4",
            unread_count: 47,
            is_muted: false,
        },
        Chat {
            id: 5,
            name: "Rust Evangelism Task Force".to_string(),
            chat_type: ChatType::Group { member_count: 1337 },
            avatar_color: "#ff7800",
            unread_count: 128,
            is_muted: true,
        },
        Chat {
            id: 6,
            name: "Mom".to_string(),
            chat_type: ChatType::Private,
            avatar_color: "#e01b24",
            unread_count: 5,
            is_muted: false,
        },
        Chat {
            id: 7,
            name: "Pizza Delivery Updates".to_string(),
            chat_type: ChatType::Channel { subscriber_count: 50000 },
            avatar_color: "#f6d32d",
            unread_count: 12,
            is_muted: true,
        },
        Chat {
            id: 8,
            name: "Existential Dread Support".to_string(),
            chat_type: ChatType::Group { member_count: 999 },
            avatar_color: "#1c71d8",
            unread_count: 3,
            is_muted: false,
        },
        Chat {
            id: 9,
            name: "Jeff from Work".to_string(),
            chat_type: ChatType::Private,
            avatar_color: "#2ec27e",
            unread_count: 0,
            is_muted: false,
        },
        Chat {
            id: 10,
            name: "Time Traveler".to_string(),
            chat_type: ChatType::Private,
            avatar_color: "#613583",
            unread_count: 0, // Messages haven't arrived yet
            is_muted: false,
        },
    ]
}

// Helper to create messages with default status
fn msg(id: u32, sender: &str, text: &str, is_outgoing: bool, time: &str, status: MessageStatus) -> Message {
    Message {
        id,
        sender: sender.to_string(),
        text: text.to_string(),
        is_outgoing,
        time: time.to_string(),
        status,
    }
}

fn incoming(id: u32, sender: &str, text: &str, time: &str) -> Message {
    msg(id, sender, text, false, time, MessageStatus::Read)
}

fn outgoing(id: u32, text: &str, time: &str, status: MessageStatus) -> Message {
    msg(id, "You", text, true, time, status)
}

pub fn get_messages() -> HashMap<u32, Vec<Message>> {
    let mut messages = HashMap::new();

    // Alice Wonderland - philosophical nonsense
    messages.insert(1, vec![
        incoming(1, "Alice", "If I had a world of my own, everything would be nonsense.", "10:23"),
        outgoing(2, "That's deep. Are you okay?", "10:24", MessageStatus::Read),
        incoming(3, "Alice", "Nothing would be what it is, because everything would be what it isn't.", "10:24"),
        outgoing(4, "I just asked about the meeting time...", "10:25", MessageStatus::Read),
        incoming(5, "Alice", "Time? Time is an illusion. The meeting is both happening and not happening until you observe the calendar invite.", "10:26"),
    ]);

    // Bob the Builder - debugging Rust
    messages.insert(2, vec![
        incoming(1, "Bob", "Can I fix it?", "14:00"),
        outgoing(2, "What's broken?", "14:01", MessageStatus::Read),
        incoming(3, "Bob", "The borrow checker is yelling at me again. It says I can't have two mutable references.", "14:02"),
        outgoing(4, "That's... that's the entire point of Rust, Bob.", "14:03", MessageStatus::Read),
        incoming(5, "Bob", "NO, I WILL FIX IT. *adds unsafe everywhere*", "14:04"),
        outgoing(6, "Bob no", "14:04", MessageStatus::Read),
        incoming(7, "Bob", "BOB YES", "14:05"),
    ]);

    // Schrödinger's Cat
    messages.insert(3, vec![
        incoming(1, "Cat", "Hey, are you there?", "??:??"),
        outgoing(2, "Yeah, what's up?", "15:30", MessageStatus::Delivered), // Maybe read, maybe not
        incoming(3, "Cat", "I'm both alive and dead right now, but mostly just tired.", "15:31"),
        incoming(4, "Cat", "Also I knocked your quantum equations off the table. They're in a superposition of broken and not broken.", "15:32"),
        outgoing(5, "Please don't observe them", "15:33", MessageStatus::Delivered),
        incoming(6, "Cat", "Too late. They're definitely broken now.", "15:33"),
    ]);

    // GNOME Enthusiasts
    messages.insert(4, vec![
        incoming(1, "gtk_fan_42", "Just installed GNOME 47. The new accent colors are chef's kiss.", "09:00"),
        incoming(2, "libadwaita_enjoyer", "Did someone say LIBADWAITA? *aggressive breathing*", "09:01"),
        outgoing(3, "I'm writing a Telegram client in GTK4 btw", "09:02", MessageStatus::Read),
        incoming(4, "gtk_fan_42", "BASED", "09:02"),
        incoming(5, "kde_spy", "KDE is better tho", "09:03"),
        incoming(6, "libadwaita_enjoyer", "How do I ban someone", "09:03"),
    ]);

    // Rust Evangelism Task Force
    messages.insert(5, vec![
        incoming(1, "ferris_official", "Daily reminder: Have you rewritten it in Rust today?", "06:00"),
        incoming(2, "memory_safe_mike", "I just rewrote my grocery list in Rust. Zero segfaults when buying milk.", "06:01"),
        outgoing(3, "I'm literally writing a Rust app right now", "06:02", MessageStatus::Read),
        incoming(4, "ferris_official", "ONE OF US. ONE OF US.", "06:02"),
        incoming(5, "async_annie", "But have you considered using async? Everything should be async. Your breakfast should be async.", "06:03"),
        incoming(6, "lifetime_larry", "Let me tell you about lifetimes for 3 hours", "06:04"),
        outgoing(7, "Please don't", "06:04", MessageStatus::Sent), // He's still talking, hasn't read it
        incoming(8, "lifetime_larry", "So basically 'a means...", "06:05"),
    ]);

    // Mom
    messages.insert(6, vec![
        incoming(1, "Mom", "Hi sweety how do I print a PDF", "11:00"),
        outgoing(2, "Click File, then Print", "11:15", MessageStatus::Read),
        incoming(3, "Mom", "Where is file", "11:16"),
        outgoing(4, "Top left corner", "11:17", MessageStatus::Read),
        incoming(5, "Mom", "I clicked something and now everything is in Spanish", "11:20"),
        incoming(6, "Mom", "Also the computer is making angry beeping noises", "11:21"),
        incoming(7, "Mom", "Nevermind I fixed it. I turned it off and on again like you always say", "11:45"),
        incoming(8, "Mom", "Love you don't forget to eat vegetables", "11:46"),
    ]);

    // Pizza Delivery Updates (Channel)
    messages.insert(7, vec![
        incoming(1, "Pizza HQ", "BREAKING: New pizza shape discovered. Scientists baffled. It's a triangle but also somehow a circle.", "12:00"),
        incoming(2, "Pizza HQ", "UPDATE: Pineapple on pizza debate enters 47th year. No resolution in sight. Casualties mounting.", "13:00"),
        incoming(3, "Pizza HQ", "URGENT: If you ordered pizza to '123 Fake Street', the driver has been circling for 3 hours. He's crying. Please respond.", "16:30"),
        incoming(4, "Pizza HQ", "REMINDER: Pizza is not a personality trait. We've seen your dating profiles. Please stop.", "18:00"),
    ]);

    // Existential Dread Support
    messages.insert(8, vec![
        incoming(1, "void_starer", "Sometimes I stare into the void of my code and the void stares back with a NullPointerException", "03:00"),
        incoming(2, "meaning_seeker", "What is the meaning of life? And why is it 42 compilation errors?", "03:01"),
        outgoing(3, "Why are we all awake at 3 AM", "03:02", MessageStatus::Read),
        incoming(4, "insomniac_dev", "Sleep is just death being shy", "03:02"),
        incoming(5, "void_starer", "I tried to git commit my feelings but got rejected", "03:03"),
        incoming(6, "meaning_seeker", "At least the coffee is warm. The coffee understands.", "03:04"),
    ]);

    // Jeff from Work
    messages.insert(9, vec![
        incoming(1, "Jeff", "Let's circle back on this and touch base offline to align our synergies", "09:00"),
        outgoing(2, "Jeff what does that mean", "09:01", MessageStatus::Read),
        incoming(3, "Jeff", "We need to leverage our core competencies to drive stakeholder value", "09:02"),
        outgoing(4, "Jeff please speak English", "09:03", MessageStatus::Read),
        incoming(5, "Jeff", "Let's take this offline and put a pin in it. I'll send a calendar invite to discuss our go-forward strategy.", "09:04"),
        outgoing(6, "I'm begging you", "09:05", MessageStatus::Read),
        incoming(7, "Jeff", "Great chat! Let's action this and circle back. Cheers!", "09:06"),
    ]);

    // Time Traveler
    messages.insert(10, vec![
        incoming(1, "Traveler", "Hey, don't mass panic in 2025 about... well, you'll see.", "??:??"),
        outgoing(2, "What?? What happens in 2025??", "20:00", MessageStatus::Sending), // Still sending to the future
        incoming(3, "Traveler", "Spoilers! But anyway, I'm messaging you from 2087. Nice app btw, it's still running. Has a few bugs though.", "??:??"),
        outgoing(4, "Wait, this app I'm building? It survives 60 years?", "20:01", MessageStatus::Sending),
        incoming(5, "Traveler", "Yeah, mostly because nobody knows how to compile Rust anymore after The Incident.", "??:??"),
        outgoing(6, "THE INCIDENT???", "20:02", MessageStatus::Sending),
        incoming(7, "Traveler", "Oops gtg, temporal police are here. Remember: avoid the blue penguins!", "??:??"),
    ]);

    messages
}

pub fn get_last_message(chat_id: u32) -> Option<Message> {
    get_messages().get(&chat_id).and_then(|msgs| msgs.last().cloned())
}
