# Orbit Imperium for iOS

Open `Orbit.xcodeproj` in Xcode. Choose the **Orbit** scheme for the official Andromeda server. The app targets iOS 17 and later and uses automatic signing. The project selects the Apple developer team used for the official build. Other developers building on their own device can select their own team and bundle identifier in Signing & Capabilities.

Connect the iPhone, select it as the run destination and press Run. Enable Developer Mode on the device if iOS prompts for it. Sign in with your existing Unbought Games account in the system browser. Orbit stores the revocable device session in Keychain. To revoke it, open **Account → Sign out of this device**.

**Empire** shows the selected colony. Tap its name to switch planets or moons. **Develop** opens Resources, Facilities, Research, Shipyard and Defense. **Galaxy** lets you select a destination and review a flight. **Fleets** shows flight status and available recalls.

Open **Menu** on a compact screen or use the sidebar on a wider display. **Inbox** combines conversations, alliance mail and reports. Its unread indicator also appears on Menu. **Alliance** opens your alliance or the recruitment directory. **Combat Simulator** uses your universe’s rules and can import an espionage report. Preparing an attack from the simulator opens a real fleet review before dispatch.

The **Orbit Local** scheme uses its own app identifier and connects to the Simulator’s loopback Orbit server. Run local development and interrupted-order checks against the disposable stack. [Local development guide](LOCAL_DEVELOPMENT.md)

Run the **OrbitTests** target with Product → Test in Xcode. The app and test folders use Xcode’s synchronized groups.
