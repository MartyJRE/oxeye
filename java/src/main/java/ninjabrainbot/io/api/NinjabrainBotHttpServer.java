package ninjabrainbot.io.api;

import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.util.Objects;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

import com.sun.net.httpserver.HttpServer;
import ninjabrainbot.event.DisposeHandler;
import ninjabrainbot.event.IDisposable;
import ninjabrainbot.event.IObservable;
import ninjabrainbot.event.ObservableField;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.model.datastate.IDataState;
import ninjabrainbot.model.domainmodel.IDomainModel;
import ninjabrainbot.model.information.InformationMessageList;
import ninjabrainbot.util.I18n;
import ninjabrainbot.util.Logger;

public class NinjabrainBotHttpServer implements IDisposable {

	private final IDataState dataState;
	private final IDomainModel domainModel;
	private final InformationMessageList informationMessageList;
	private final NinjabrainBotPreferences preferences;
	private final ApiControl control;
	private final DisposeHandler disposeHandler = new DisposeHandler();

	private HttpServer httpServer;
	private ApiV1HttpHandler apiV1HttpHandler;
	private ExecutorService requestExecutorService;
	private ExecutorService eventExecutorService;
	// The address of the last attempt to start, null if the server should not run
	private InetSocketAddress address;
	private final ObservableField<String> error = new ObservableField<>(null);

	/**
	 * @param clipboardInput receives text from the API that should be handled as if it was copied
	 */
	public NinjabrainBotHttpServer(IDataState dataState, IDomainModel domainModel, InformationMessageList informationMessageList, NinjabrainBotPreferences preferences, Consumer<String> clipboardInput) {
		this.dataState = dataState;
		this.domainModel = domainModel;
		this.informationMessageList = informationMessageList;
		this.preferences = preferences;
		control = new ApiControl(preferences, clipboardInput);
		updateHttpServerStatus();

		disposeHandler.add(preferences.enableHttpServer.whenModified().subscribe(this::updateHttpServerStatus));
		disposeHandler.add(preferences.httpPort.whenModified().subscribe(this::updateHttpServerStatus));
		disposeHandler.add(preferences.apiLocalOnly.whenModified().subscribe(this::updateHttpServerStatus));
	}

	/**
	 * Why the server could not start, null if it could or is switched off.
	 */
	public IObservable<String> error() {
		return error;
	}

	private void updateHttpServerStatus() {
		InetSocketAddress newAddress = preferences.enableHttpServer.get() ? getAddress() : null;
		if (Objects.equals(newAddress, address))
			return;

		address = newAddress;
		if (httpServer != null)
			stopHttpServer();
		error.set(null);
		if (address != null)
			startHttpServer();
	}

	private InetSocketAddress getAddress() {
		int port = (int) preferences.httpPort.get();
		return preferences.apiLocalOnly.get() ? new InetSocketAddress(InetAddress.getLoopbackAddress(), port) : new InetSocketAddress(port);
	}

	private void startHttpServer() {
		try {
			httpServer = HttpServer.create(address, 0);
		} catch (IOException e) {
			Logger.log("Cannot start the HTTP server on port " + address.getPort() + ": " + e);
			error.set(I18n.get("settings.api_port_unavailable", address.getPort(), e.getMessage()));
			return;
		}
		if (requestExecutorService == null) {
			// A client that stalls blocks its thread
			requestExecutorService = Executors.newCachedThreadPool(runnable -> createDaemonThread(runnable, "HTTP request"));
			// A single thread keeps the events in order
			eventExecutorService = Executors.newSingleThreadExecutor(runnable -> createDaemonThread(runnable, "HTTP events"));
		}
		apiV1HttpHandler = new ApiV1HttpHandler(dataState, domainModel, informationMessageList, eventExecutorService, control);
		httpServer.createContext("/api/v1", apiV1HttpHandler);
		httpServer.setExecutor(requestExecutorService);
		httpServer.start();
		Logger.log("HTTP server started on port " + address.getPort());
	}

	private static Thread createDaemonThread(Runnable runnable, String name) {
		Thread thread = new Thread(runnable, name);
		thread.setDaemon(true);
		return thread;
	}

	private void stopHttpServer() {
		apiV1HttpHandler.dispose();
		apiV1HttpHandler = null;
		httpServer.stop(0);
		httpServer = null;
		Logger.log("HTTP server stopped");
	}

	@Override
	public void dispose() {
		if (httpServer != null) {
			httpServer.stop(0);
		}
		if (apiV1HttpHandler != null) {
			apiV1HttpHandler.dispose();
		}
		disposeHandler.dispose();
	}
}

