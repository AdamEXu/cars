package com.shilapi.xcertplay.network

import java.net.Socket

object TcpLiveness {
    fun configure(socket: Socket, diagnostic: (String) -> Unit): Unit = error("Unexpected socket use")
}
