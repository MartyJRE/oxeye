package ninjabrainbot.event;

import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;

public class ObservableProperty<T> implements ISubscribable<T>, IUnsubscribable<T> {

	// Can be modified by other threads or by the subscribers during notification
	protected final List<Consumer<T>> subscribers;

	public ObservableProperty() {
		subscribers = new CopyOnWriteArrayList<>();
	}

	@Override
	public Subscription subscribe(Consumer<T> subscriber) {
		subscribers.add(subscriber);
		return new Subscription(this, subscriber);
	}

	@Override
	public void unsubscribe(Consumer<T> subscriber) {
		subscribers.remove(subscriber);
	}

	public void notifySubscribers(T changed) {
		for (Consumer<T> subscriber : subscribers) {
			subscriber.accept(changed);
		}
	}

	public int subscriberCount() {
		return subscribers.size();
	}

}
