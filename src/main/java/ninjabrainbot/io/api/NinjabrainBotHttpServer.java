package ninjabrainbot.io.api;

import java.io.IOException;
import java.net.InetSocketAddress;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

import com.sun.net.httpserver.HttpServer;
import ninjabrainbot.event.DisposeHandler;
import ninjabrainbot.event.IDisposable;
import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.model.datastate.IDataState;
import ninjabrainbot.model.domainmodel.IDomainModel;
import ninjabrainbot.model.information.InformationMessageList;
import ninjabrainbot.util.Logger;

public class NinjabrainBotHttpServer implements IDisposable {

	private final IDataState dataState;
	private final IDomainModel domainModel;
	private final InformationMessageList informationMessageList;
	private final NinjabrainBotPreferences preferences;
	private final int port;
	private final DisposeHandler disposeHandler = new DisposeHandler();

	private HttpServer httpServer;
	private ApiV1HttpHandler apiV1HttpHandler;
	private ExecutorService requestExecutorService;
	private ExecutorService eventExecutorService;
	private Exception error;

	public NinjabrainBotHttpServer(IDataState dataState, IDomainModel domainModel, InformationMessageList informationMessageList, NinjabrainBotPreferences preferences) {
		this(dataState, domainModel, informationMessageList, preferences, 52533);
	}

	NinjabrainBotHttpServer(IDataState dataState, IDomainModel domainModel, InformationMessageList informationMessageList, NinjabrainBotPreferences preferences, int port) {
		this.port = port;
		this.dataState = dataState;
		this.domainModel = domainModel;
		this.informationMessageList = informationMessageList;
		this.preferences = preferences;
		updateHttpServerStatus();

		disposeHandler.add(preferences.enableHttpServer.whenModified().subscribe(this::updateHttpServerStatus));
	}

	private void updateHttpServerStatus() {
		if (preferences.enableHttpServer.get()) {
			if (httpServer == null)
				startHttpServer(port);
		} else {
			if (httpServer != null)
				stopHttpServer();
		}
	}

	private void startHttpServer(int port) {
		error = null;
		try {
			httpServer = HttpServer.create(new InetSocketAddress(port), 0);
		} catch (IOException e) {
			Logger.log(e.toString());
			error = e;
			return;
		}
		if (requestExecutorService == null) {
			// A client that stalls blocks its thread
			requestExecutorService = Executors.newCachedThreadPool(runnable -> createDaemonThread(runnable, "HTTP request"));
			// A single thread keeps the events in order
			eventExecutorService = Executors.newSingleThreadExecutor(runnable -> createDaemonThread(runnable, "HTTP events"));
		}
		apiV1HttpHandler = new ApiV1HttpHandler(dataState, domainModel, informationMessageList, eventExecutorService);
		httpServer.createContext("/api/v1", apiV1HttpHandler);
		httpServer.setExecutor(requestExecutorService);
		httpServer.start();
		Logger.log("HTTP server started on port " + port);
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

