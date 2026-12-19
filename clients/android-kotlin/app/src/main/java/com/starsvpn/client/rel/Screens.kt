package com.starsvpn.client.rel

/**
 * Route table for the full StarsVPN app navigation.
 *
 * This object is the single source of truth for route names. Every entry maps
 * to a future composable (doc comment per screen). The scaffold implements
 * only Dashboard; the remaining 21 screens are declared here so navigation,
 * deep links, and analytics wiring all share one vocabulary from day one.
 */
object Screens {

    /** Onboarding: value proposition and honest description of the network. */
    const val WELCOME = "welcome"

    /** Wallet creation/import flow (planned composable: WalletSetupScreen). */
    const val WALLET_SETUP = "wallet_setup"

    /** Security profile selection + kill-switch opt-in (SecuritySetupScreen). */
    const val SECURITY_SETUP = "security_setup"

    /** Main connection dashboard (DashboardScreen — implemented in this scaffold). */
    const val DASHBOARD = "dashboard"

    /** World map of nodes (GlobalMapScreen). */
    const val GLOBAL_MAP = "global_map"

    /** Country-level node browser (CountryListScreen). */
    const val COUNTRY_LIST = "country_list"

    /** City-level node browser (CityListScreen). */
    const val CITY_LIST = "city_list"

    /** Node marketplace with provider offers (MarketplaceScreen). */
    const val MARKETPLACE = "marketplace"

    /** Provider details, SLA, pricing (ProviderProfileScreen). */
    const val PROVIDER_PROFILE = "provider_profile"

    /** Live session details: state machine trace, profile, endpoint (ConnectionDetailsScreen). */
    const val CONNECTION_DETAILS = "connection_details"

    /** Multi-hop route builder (MultiHopBuilderScreen). */
    const val MULTI_HOP_BUILDER = "multi_hop_builder"

    /** Wallet home: addresses, balances from chain only, never fabricated (WalletScreen). */
    const val WALLET = "wallet"

    /** STV token balance + history (StvBalanceScreen). */
    const val STV_BALANCE = "stv_balance"

    /** Payment flows for provider billing (PaymentsScreen). */
    const val PAYMENTS = "payments"

    /** Staking UI for token holders (StakingScreen). */
    const val STAKING = "staking"

    /** Usage analytics from Room records only (UsageAnalyticsScreen). */
    const val USAGE_ANALYTICS = "usage_analytics"

    /** Favorite nodes management (FavoritesScreen). */
    const val FAVORITES = "favorites"

    /** Notification preferences and inbox (NotificationsScreen). */
    const val NOTIFICATIONS = "notifications"

    /** App settings incl. DataStore-backed toggles (SettingsScreen). */
    const val SETTINGS = "settings"

    /** Security center: profile strength, key custody status (SecurityCenterScreen). */
    const val SECURITY_CENTER = "security_center"

    /** Privacy center: what is stored/sent/never-collected (PrivacyCenterScreen). */
    const val PRIVACY_CENTER = "privacy_center"

    /** Troubleshooting: diagnostics and support (TroubleshootingScreen). */
    const val TROUBLESHOOTING = "troubleshooting"

    /** All routes, useful for graph construction and exhaustive tests. */
    val ALL: List<String> = listOf(
        WELCOME, WALLET_SETUP, SECURITY_SETUP, DASHBOARD, GLOBAL_MAP, COUNTRY_LIST,
        CITY_LIST, MARKETPLACE, PROVIDER_PROFILE, CONNECTION_DETAILS, MULTI_HOP_BUILDER,
        WALLET, STV_BALANCE, PAYMENTS, STAKING, USAGE_ANALYTICS, FAVORITES,
        NOTIFICATIONS, SETTINGS, SECURITY_CENTER, PRIVACY_CENTER, TROUBLESHOOTING,
    )
}
