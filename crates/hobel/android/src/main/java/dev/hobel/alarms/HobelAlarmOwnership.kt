package dev.hobel.alarms

internal class HobelAlarmOwnership<T : AutoCloseable>(private val open: (Ring) -> T) {
    private var token: String? = null
    private var resource: T? = null

    fun update(ring: Ring?) {
        if (ring?.token == token) return
        clear()
        if (ring != null) {
            val next = open(ring)
            token = ring.token
            resource = next
        }
    }

    fun clear() {
        val old = resource
        resource = null
        token = null
        old?.close()
    }
}
